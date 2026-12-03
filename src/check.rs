//! Scans a path for manifests and applies the SK095 rules.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::catalog::{Catalog, normalize_name};
use crate::manifest::{Dependency, Lock, ecosystem_of, lock_file_name, parse_lock, parse_manifest};
use crate::{MAX_DEPTH, MAX_ENTRIES, MAX_FILE_BYTES, MAX_NAME_BYTES};

type Rule = (&'static str, &'static str);

const R01: Rule = ("SK095-R01", "error");
const R02: Rule = ("SK095-R02", "error");
const R03: Rule = ("SK095-R03", "warning");
const R04: Rule = ("SK095-R04", "warning");
const R05: Rule = ("SK095-R05", "error");
const R06: Rule = ("SK095-R06", "warning");

/// One suspicious dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The dependency name as written in the manifest.
    pub name: String,
    /// The manifest path, relative to the scanned directory, with `/` separators.
    pub file: String,
    /// The 1-based line of the dependency in the manifest.
    pub line: usize,
    /// The rule id, `SK095-R01` to `SK095-R06`.
    pub rule: &'static str,
    /// `error` or `warning`.
    pub severity: &'static str,
    /// A short explanation.
    pub message: String,
    /// The closest known name or version, when there is one.
    pub suggestion: Option<String>,
}

struct Context<'a> {
    eco: &'a str,
    file: &'a str,
    catalog: &'a Catalog,
    lock_name: Option<&'static str>,
    lock: Option<&'a Lock>,
}

fn io_error(path: &Path, err: &std::io::Error) -> Error {
    Error::Io(format!("{}: {}", path.display(), err.kind()))
}

pub(crate) fn read_capped(path: &Path) -> Result<String, Error> {
    let file = fs::File::open(path).map_err(|e| io_error(path, &e))?;
    let mut text = String::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| io_error(path, &e))?;
    if text.len() as u64 > MAX_FILE_BYTES {
        let message = format!("{} exceeds {MAX_FILE_BYTES} bytes", path.display());
        return Err(Error::TooLarge(message));
    }
    Ok(text)
}

fn walk(dir: &Path, depth: usize, files: &mut Vec<PathBuf>, seen: &mut usize) -> Result<(), Error> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| io_error(dir, &e))? {
        entries.push(entry.map_err(|e| io_error(dir, &e))?);
    }
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        *seen += 1;
        if *seen > MAX_ENTRIES {
            return Err(Error::Limit(format!("more than {MAX_ENTRIES} entries")));
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let kind = entry.file_type().map_err(|e| io_error(dir, &e))?;
        if kind.is_dir() {
            let skipped = name.starts_with('.') || name == "node_modules" || name == "target";
            if depth < MAX_DEPTH && !skipped {
                walk(&entry.path(), depth + 1, files, seen)?;
            }
        } else if kind.is_file() && ecosystem_of(&name).is_some() {
            files.push(entry.path());
        }
    }
    Ok(())
}

fn shown_path(file: &Path, root: &Path, root_is_file: bool) -> String {
    let relative = if root_is_file {
        Path::new(file.file_name().unwrap_or_default())
    } else {
        file.strip_prefix(root).unwrap_or(file)
    };
    let mut parts = Vec::new();
    for component in relative.components() {
        parts.push(component.as_os_str().to_string_lossy().into_owned());
    }
    parts.join("/")
}

/// Scans a manifest file, or every manifest below a directory, without network access.
///
/// Symbolic links below the directory are not followed; `node_modules`, `target` and
/// hidden directories are skipped. Findings are sorted by file, line, rule and name.
///
/// # Errors
///
/// [`Error::Io`] when something cannot be read, [`Error::Usage`] when the path is a file
/// that is not a supported manifest, [`Error::TooLarge`] for a file over
/// [`MAX_FILE_BYTES`] and [`Error::Limit`] when too many entries are visited.
pub fn check_path(path: &Path, catalog: &Catalog) -> Result<Vec<Finding>, Error> {
    let meta = fs::metadata(path).map_err(|e| io_error(path, &e))?;
    let mut files = Vec::new();
    if meta.is_file() {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if ecosystem_of(name).is_none() {
            return Err(Error::Usage("not a supported manifest file".to_string()));
        }
        files.push(path.to_path_buf());
    } else if meta.is_dir() {
        let mut seen = 0;
        walk(path, 0, &mut files, &mut seen)?;
    } else {
        return Err(Error::Usage(
            "path is neither a file nor a directory".to_string(),
        ));
    }
    let mut findings = Vec::new();
    for file in &files {
        let shown = shown_path(file, path, meta.is_file());
        findings.extend(check_manifest(file, &shown, catalog)?);
    }
    findings.sort_by(|a, b| {
        let left = (&a.file, a.line, a.rule, &a.name);
        let right = (&b.file, b.line, b.rule, &b.name);
        left.cmp(&right)
    });
    Ok(findings)
}

fn read_lock(eco: &str, path: &Path) -> Result<Option<Lock>, Error> {
    if path.is_file() {
        Ok(Some(parse_lock(eco, &read_capped(path)?)))
    } else {
        Ok(None)
    }
}

fn check_manifest(file: &Path, shown: &str, catalog: &Catalog) -> Result<Vec<Finding>, Error> {
    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let Some(eco) = ecosystem_of(name) else {
        return Ok(Vec::new());
    };
    let text = read_capped(file)?;
    let lock_name = lock_file_name(eco);
    let lock = match lock_name {
        Some(lock_file) => read_lock(eco, &file.with_file_name(lock_file))?,
        None => None,
    };
    let ctx = Context {
        eco,
        file: shown,
        catalog,
        lock_name,
        lock: lock.as_ref(),
    };
    let deps = parse_manifest(eco, &text);
    Ok(deps
        .iter()
        .flat_map(|d| check_dependency(&ctx, d))
        .collect())
}

fn finding(
    ctx: &Context<'_>,
    dep: &Dependency,
    rule: Rule,
    message: String,
    suggestion: Option<String>,
) -> Finding {
    Finding {
        name: dep.name.clone(),
        file: ctx.file.to_string(),
        line: dep.line,
        rule: rule.0,
        severity: rule.1,
        message,
        suggestion,
    }
}

fn check_dependency(ctx: &Context<'_>, dep: &Dependency) -> Vec<Finding> {
    if dep.name.len() > MAX_NAME_BYTES {
        return Vec::new();
    }
    let known = ctx.catalog.contains(ctx.eco, &dep.name);
    let mut out = Vec::new();
    if !known {
        out.extend(name_findings(ctx, dep));
    }
    out.extend(lock_findings(ctx, dep, known));
    if dep.alt_source && !dep.has_revision {
        let message = "git or URL source without a revision; pin a commit, tag or branch";
        out.push(finding(ctx, dep, R06, message.to_string(), None));
    }
    out
}

fn name_findings(ctx: &Context<'_>, dep: &Dependency) -> Vec<Finding> {
    let mut out = Vec::new();
    let catalog = ctx.catalog;
    let name = normalize_name(ctx.eco, &dep.name);
    if let Some(pattern) = catalog.fillers().find(|p| name.contains(*p)) {
        let stripped = name.replacen(pattern, "", 1);
        let hint = catalog.contains(ctx.eco, &stripped).then_some(stripped);
        let message = format!("unknown name with filler pattern \"{pattern}\"");
        out.push(finding(ctx, dep, R01, message, hint));
    }
    if let Some(near) = catalog.closest(ctx.eco, &dep.name) {
        let message = format!("unknown name one edit away from known package \"{near}\"");
        out.push(finding(ctx, dep, R02, message, Some(near)));
    }
    let scope = dep
        .name
        .strip_prefix('@')
        .and_then(|_| dep.name.split_once('/'));
    let unknown = scope
        .map(|(s, _)| s)
        .filter(|s| ctx.eco == "npm" && !catalog.has_scope(s));
    if let Some(scope) = unknown {
        let message = format!("scope \"{scope}\" is not in the local catalog");
        out.push(finding(ctx, dep, R04, message, None));
    }
    out
}

fn lock_findings(ctx: &Context<'_>, dep: &Dependency, known: bool) -> Vec<Finding> {
    let Some(lock_name) = ctx.lock_name else {
        return Vec::new();
    };
    let Some(lock) = ctx.lock else {
        let message = format!("lockfile {lock_name} not found next to the manifest");
        return vec![finding(ctx, dep, R03, message, None)];
    };
    let Some(versions) = lock.get(&normalize_name(ctx.eco, &dep.name)) else {
        let message = format!("no entry in {lock_name}");
        return vec![finding(ctx, dep, R03, message, None)];
    };
    let pinned = exact_version(ctx.eco, &dep.spec).filter(|v| known && !versions.contains(v));
    match pinned {
        Some(version) => {
            let message = format!("version \"{version}\" is not in {lock_name}");
            let hint = versions.iter().next_back().cloned();
            vec![finding(ctx, dep, R05, message, hint)]
        }
        None => Vec::new(),
    }
}

fn semver_exact(spec: &str) -> Option<String> {
    let allowed = spec
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'));
    let parts: Vec<&str> = spec.splitn(3, '.').collect();
    let numeric = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let valid = allowed
        && parts.len() == 3
        && numeric(parts[0])
        && numeric(parts[1])
        && parts[2].starts_with(|c: char| c.is_ascii_digit());
    valid.then(|| spec.to_string())
}

/// The exact version a manifest pins, when it pins one.
fn exact_version(eco: &str, spec: &str) -> Option<String> {
    let spec = spec.trim();
    match eco {
        "npm" => semver_exact(spec),
        "crates" => spec.strip_prefix('=').and_then(|v| semver_exact(v.trim())),
        "go" => spec.starts_with('v').then(|| spec.to_string()),
        _ => None,
    }
}
