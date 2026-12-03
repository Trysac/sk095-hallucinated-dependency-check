//! Minimal, line-oriented readers for manifests and lockfiles. They never execute anything.

use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::normalize_name;

/// A dependency declared in a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Dependency {
    pub name: String,
    pub spec: String,
    pub line: usize,
    pub alt_source: bool,
    pub has_revision: bool,
}

/// Locked versions per normalized package name.
pub(crate) type Lock = BTreeMap<String, BTreeSet<String>>;

const NPM_SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];
const REV_KEYS: [&str; 3] = ["rev", "tag", "branch"];
const CARGO_SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

pub(crate) fn ecosystem_of(file_name: &str) -> Option<&'static str> {
    match file_name {
        "package.json" => Some("npm"),
        "requirements.txt" => Some("pypi"),
        "Cargo.toml" => Some("crates"),
        "go.mod" => Some("go"),
        "pom.xml" => Some("maven"),
        _ => None,
    }
}

pub(crate) fn lock_file_name(eco: &str) -> Option<&'static str> {
    match eco {
        "npm" => Some("package-lock.json"),
        "crates" => Some("Cargo.lock"),
        "go" => Some("go.sum"),
        _ => None,
    }
}

pub(crate) fn parse_manifest(eco: &str, text: &str) -> Vec<Dependency> {
    match eco {
        "npm" => package_json(text),
        "pypi" => requirements(text),
        "crates" => cargo_toml(text),
        "go" => go_mod(text),
        _ => pom_xml(text),
    }
}

fn dep(name: &str, spec: &str, line: usize, alt_source: bool) -> Dependency {
    Dependency {
        name: name.to_string(),
        spec: spec.to_string(),
        line,
        alt_source,
        has_revision: false,
    }
}

/// Whether a pip URL requirement pins a ref with `@ref` in its path.
fn pip_has_revision(line: &str) -> bool {
    let Some((_, after)) = line.split_once("://") else {
        return false;
    };
    let path = after.split_once('/').map_or("", |(_, p)| p);
    let path = path.split('#').next().unwrap_or("");
    path.split_once('@').is_some_and(|(_, r)| !r.is_empty())
}

fn unquote(value: &str) -> String {
    value.trim().trim_matches('"').to_string()
}

fn is_npm_alt_source(spec: &str) -> bool {
    let prefixed =
        spec.starts_with("git") || spec.starts_with("http") || spec.starts_with("bitbucket:");
    let shorthand =
        spec.contains('/') && !spec.contains(':') && !spec.starts_with(['.', '/', '~', '@']);
    prefixed || shorthand
}

#[derive(Debug, PartialEq, Eq)]
enum Tok {
    Open,
    Close,
    Colon,
    Str(String),
    Other,
}

/// Splits JSON text into structural tokens with their 1-based lines.
fn json_tokens(text: &str) -> Vec<(Tok, usize)> {
    let mut out = Vec::new();
    let mut line = 1;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\n' => line += 1,
            c if c.is_whitespace() => {}
            '{' | '[' => out.push((Tok::Open, line)),
            '}' | ']' => out.push((Tok::Close, line)),
            ':' => out.push((Tok::Colon, line)),
            '"' => {
                let start = line;
                let mut value = String::new();
                while let Some(d) = chars.next() {
                    match d {
                        '"' => break,
                        '\\' => value.extend(chars.next()),
                        '\n' => {
                            line += 1;
                            value.push(d);
                        }
                        _ => value.push(d),
                    }
                }
                out.push((Tok::Str(value), start));
            }
            _ => out.push((Tok::Other, line)),
        }
    }
    out
}

fn npm_dep(name: &str, spec: &str, line: usize) -> Dependency {
    let mut found = dep(name, spec, line, is_npm_alt_source(spec));
    found.has_revision = spec.split_once('#').is_some_and(|(_, r)| !r.is_empty());
    found
}

fn package_json(text: &str) -> Vec<Dependency> {
    let toks = json_tokens(text);
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < toks.len() {
        match &toks[i].0 {
            Tok::Open => depth += 1,
            Tok::Close => depth = depth.saturating_sub(1),
            Tok::Str(key) if depth == 1 && NPM_SECTIONS.contains(&key.as_str()) => {
                let opens = matches!(toks.get(i + 1), Some((Tok::Colon, _)))
                    && matches!(toks.get(i + 2), Some((Tok::Open, _)));
                if opens {
                    i += 3;
                    while i < toks.len() && toks[i].0 != Tok::Close {
                        if let (Tok::Str(name), line) = &toks[i]
                            && matches!(toks.get(i + 1), Some((Tok::Colon, _)))
                            && let Some((Tok::Str(spec), _)) = toks.get(i + 2)
                        {
                            out.push(npm_dep(name, spec, *line));
                            i += 3;
                        } else {
                            i += 1;
                        }
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

fn url_name(line: &str) -> String {
    if let Some((_, egg)) = line.split_once("#egg=") {
        return egg.split(['&', ' ']).next().unwrap_or("").to_string();
    }
    if let Some((before, _)) = line.split_once(" @ ") {
        return before.split('[').next().unwrap_or("").trim().to_string();
    }
    let tail = line.split(['#', '?', '@']).next().unwrap_or("");
    let last = tail.rsplit('/').next().unwrap_or("");
    last.trim_end_matches(".git").to_string()
}

fn split_requirement(line: &str) -> (String, String) {
    let found = line.find(|c: char| "=<>!~[;@ ,(".contains(c));
    let end = found.unwrap_or(line.len());
    let name = line[..end].to_string();
    let mut rest = line[end..].trim();
    if rest.starts_with('[') {
        rest = rest.split_once(']').map_or("", |(_, tail)| tail).trim();
    }
    let spec = rest.split(';').next().unwrap_or("").trim();
    (name, spec.to_string())
}

fn requirements(text: &str) -> Vec<Dependency> {
    let mut out = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let mut line = raw.split(" #").next().unwrap_or("").trim();
        if let Some(rest) = line.strip_prefix("-e ") {
            line = rest.trim();
        }
        if line.is_empty() || line.starts_with('#') || line.starts_with('-') {
            continue;
        }
        let alt_source = line.contains("://") || line.starts_with("git+");
        let (name, spec) = if alt_source {
            (url_name(line), String::new())
        } else {
            split_requirement(line)
        };
        if !name.is_empty() {
            let mut found = dep(&name, &spec, index + 1, alt_source);
            found.has_revision = alt_source && pip_has_revision(line);
            out.push(found);
        }
    }
    out
}

fn inline_field(value: &str, key: &str) -> Option<String> {
    value.match_indices(key).find_map(|(pos, _)| {
        let before = value[..pos].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_') {
            return None;
        }
        let rest = value[pos + key.len()..].trim_start().strip_prefix('=')?;
        let rest = rest.trim_start().strip_prefix('"')?;
        rest.split('"').next().map(str::to_string)
    })
}

fn table_dependency(header: &str, line: usize) -> Option<Dependency> {
    for section in CARGO_SECTIONS {
        let prefix = format!("{section}.");
        if let Some(name) = header.strip_prefix(&prefix) {
            return Some(dep(name.trim_matches('"'), "", line, false));
        }
    }
    None
}

fn cargo_toml(text: &str) -> Vec<Dependency> {
    let mut out = Vec::new();
    let mut in_deps = false;
    let mut table: Option<Dependency> = None;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with('[') {
            out.extend(table.take());
            let header = line.trim_matches(|c: char| c == '[' || c == ']').trim();
            in_deps = CARGO_SECTIONS.contains(&header);
            table = table_dependency(header, index + 1);
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if let Some(current) = table.as_mut() {
            if key == "version" {
                current.spec = unquote(value);
            } else if key == "git" {
                current.alt_source = true;
            } else if REV_KEYS.contains(&key) {
                current.has_revision = true;
            }
        } else if in_deps {
            let name = key.split('.').next().unwrap_or(key).trim_matches('"');
            let inline = value.starts_with('{');
            let alt = inline && inline_field(value, "git").is_some();
            let spec = if inline {
                inline_field(value, "version").unwrap_or_default()
            } else {
                unquote(value)
            };
            let mut found = dep(name, &spec, index + 1, alt);
            found.has_revision =
                inline && REV_KEYS.iter().any(|k| inline_field(value, k).is_some());
            out.push(found);
        }
    }
    out.extend(table);
    out
}

fn go_mod(text: &str) -> Vec<Dependency> {
    let mut out = Vec::new();
    let mut block = false;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.split("//").next().unwrap_or("").trim();
        let entry = if block && line == ")" {
            block = false;
            continue;
        } else if block {
            line
        } else if line.starts_with("require (") {
            block = true;
            continue;
        } else if let Some(rest) = line.strip_prefix("require ") {
            rest.trim()
        } else {
            continue;
        };
        let mut parts = entry.split_whitespace();
        if let (Some(name), Some(version)) = (parts.next(), parts.next()) {
            out.push(dep(name, version, index + 1, false));
        }
    }
    out
}

#[derive(Default)]
struct PomEntry {
    line: usize,
    group: String,
    artifact: String,
    version: String,
}

fn tag_text(line: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = line.find(&open)? + open.len();
    let end = line[start..].find(&close)?;
    Some(line[start..start + end].trim().to_string())
}

fn pom_xml(text: &str) -> Vec<Dependency> {
    let mut out = Vec::new();
    let mut current: Option<PomEntry> = None;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.contains("<dependency>") {
            current = Some(PomEntry {
                line: index + 1,
                ..PomEntry::default()
            });
        }
        if let Some(entry) = current.as_mut() {
            entry.group = tag_text(line, "groupId").unwrap_or(std::mem::take(&mut entry.group));
            entry.artifact =
                tag_text(line, "artifactId").unwrap_or(std::mem::take(&mut entry.artifact));
            entry.version = tag_text(line, "version").unwrap_or(std::mem::take(&mut entry.version));
        }
        let closed = if line.contains("</dependency>") {
            current.take()
        } else {
            None
        };
        if let Some(entry) = closed.filter(|e| !e.artifact.is_empty()) {
            let name = if entry.group.is_empty() {
                entry.artifact.clone()
            } else {
                format!("{}:{}", entry.group, entry.artifact)
            };
            out.push(dep(&name, &entry.version, entry.line, false));
        }
    }
    out
}

fn record(lock: &mut Lock, eco: &str, name: &str, version: &str) {
    lock.entry(normalize_name(eco, name))
        .or_default()
        .insert(version.to_string());
}

pub(crate) fn parse_lock(eco: &str, text: &str) -> Lock {
    let mut lock = Lock::new();
    match eco {
        "npm" => npm_lock(text, &mut lock),
        "crates" => cargo_lock(text, &mut lock),
        _ => go_sum(text, &mut lock),
    }
    lock
}

fn npm_lock(text: &str, lock: &mut Lock) {
    let mut current: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        let entry = trimmed
            .strip_prefix("\"node_modules/")
            .filter(|_| trimmed.ends_with('{'));
        if let Some(rest) = entry {
            let key = rest.split('"').next().unwrap_or("");
            current = key.rsplit("node_modules/").next().map(str::to_string);
        } else if let Some(rest) = trimmed.strip_prefix("\"version\": \"") {
            let version = rest.split('"').next().unwrap_or("");
            if let Some(name) = &current {
                record(lock, "npm", name, version);
            }
        }
    }
}

fn cargo_lock(text: &str, lock: &mut Lock) {
    let mut current: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("name = \"") {
            current = rest.split('"').next().map(str::to_string);
        } else if let Some(rest) = trimmed.strip_prefix("version = \"") {
            let version = rest.split('"').next().unwrap_or("");
            if let Some(name) = &current {
                record(lock, "crates", name, version);
            }
        }
    }
}

fn go_sum(text: &str, lock: &mut Lock) {
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(name), Some(version)) = (parts.next(), parts.next()) {
            record(lock, "go", name, version.trim_end_matches("/go.mod"));
        }
    }
}
