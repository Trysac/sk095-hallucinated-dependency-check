//! Tests of the public API and of the `dep-halluc` binary. Every sample is inert data.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use hallucinated_dependency_check::{
    Catalog, Error, Finding, check_path, render_json, render_md, run,
};

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("dh-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, content: &str) {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn scan(dir: &Path) -> Vec<Finding> {
    check_path(dir, &Catalog::bundled()).unwrap()
}

fn tags(findings: &[Finding]) -> Vec<String> {
    findings
        .iter()
        .map(|f| format!("{}:{}", f.line, f.rule))
        .collect()
}

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn acceptance_literals_documented() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let readme = fs::read_to_string(root.join("README.md")).unwrap();
    for heading in ["## Install", "## Usage", "## Exit codes"] {
        assert!(readme.contains(heading), "README.md lacks {heading}");
    }
    assert!(readme.lines().count() <= 70);
    assert!(root.join("docs/usage.md").is_file());
    assert!(root.join("docs/rules.md").is_file());
    let skill =
        fs::read_to_string(root.join("skill/hallucinated-dependency-check/SKILL.md")).unwrap();
    assert!(skill.contains("Use when"));
    let usage = fs::read_to_string(root.join("docs/usage.md")).unwrap();
    for flag in ["--format json", "--format md"] {
        assert!(
            usage.contains(flag) || readme.contains(flag),
            "missing {flag}"
        );
    }
}

#[test]
fn pack_layout_names_are_stated() {
    // The private pack is never read here; only its documented names are listed.
    let names = [
        "pro/hallucinated-dependency-check/",
        "templates/report.md",
        "pro/listing.md",
    ];
    assert!(names.iter().all(|n| n.contains('/')));
}

fn npm_manifest(deps: &str) -> String {
    format!("{{\n  \"dependencies\": {{\n{deps}\n  }}\n}}\n")
}

fn npm_lock(entries: &[(&str, &str)]) -> String {
    let mut out =
        String::from("{\n  \"packages\": {\n    \"\": {\n      \"name\": \"demo\"\n    }");
    for (name, version) in entries {
        let _ = write!(
            out,
            ",\n    \"node_modules/{name}\": {{\n      \"version\": \"{version}\"\n    }}"
        );
    }
    out.push_str("\n  }\n}\n");
    out
}

fn copy_fixture(name: &str, dest: &Path) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let file = entry.file_name().to_string_lossy().into_owned();
        let target = match file.strip_suffix(".txt") {
            Some(stem) if stem.contains('.') => stem.to_string(),
            _ => file.clone(),
        };
        fs::copy(entry.path(), dest.join(target)).unwrap();
    }
}

#[test]
fn r01_flags_filler_names_and_spares_the_rest() {
    let dir = workdir("r01");
    write(
        &dir,
        "requirements.txt",
        "requests-pro-ai\nnewthingy\nrequests\n",
    );
    let findings = scan(&dir);
    assert_eq!(tags(&findings), ["1:SK095-R01"]);
    assert_eq!(findings[0].suggestion.as_deref(), Some("requests"));
    assert_eq!(findings[0].severity, "error");
}

#[test]
fn r02_flags_a_transposed_name() {
    let dir = workdir("r02");
    write(
        &dir,
        "requirements.txt",
        "reqeusts==2.31.0\nrequests==2.31.0\nzzzzzzzz\n",
    );
    let findings = scan(&dir);
    assert_eq!(tags(&findings), ["1:SK095-R02"]);
    assert_eq!(findings[0].suggestion.as_deref(), Some("requests"));
}

#[test]
fn r03_needs_a_lock_entry() {
    let dir = workdir("r03");
    write(
        &dir,
        "package.json",
        &npm_manifest("    \"lodash\": \"^4.17.21\""),
    );
    let findings = scan(&dir);
    assert_eq!(tags(&findings), ["3:SK095-R03"]);
    assert!(findings[0].message.contains("package-lock.json"));
    write(
        &dir,
        "package-lock.json",
        &npm_lock(&[("lodash", "4.17.21")]),
    );
    assert_eq!(scan(&dir).len(), 0);
}

#[test]
fn r04_flags_an_unknown_scope_only() {
    let dir = workdir("r04");
    let deps = "    \"@fakescope/widget\": \"1.0.0\",\n    \"@babel/core\": \"7.24.0\"";
    write(&dir, "package.json", &npm_manifest(deps));
    let lock = npm_lock(&[("@fakescope/widget", "1.0.0"), ("@babel/core", "7.24.0")]);
    write(&dir, "package-lock.json", &lock);
    assert_eq!(tags(&scan(&dir)), ["3:SK095-R04"]);
}

#[test]
fn r05_flags_a_pinned_version_missing_from_the_lock() {
    let dir = workdir("r05");
    write(
        &dir,
        "package-lock.json",
        &npm_lock(&[("lodash", "4.17.20")]),
    );
    write(
        &dir,
        "package.json",
        &npm_manifest("    \"lodash\": \"4.17.21\""),
    );
    let findings = scan(&dir);
    assert_eq!(tags(&findings), ["3:SK095-R05"]);
    assert_eq!(findings[0].suggestion.as_deref(), Some("4.17.20"));
    write(
        &dir,
        "package.json",
        &npm_manifest("    \"lodash\": \"4.17.20\""),
    );
    assert_eq!(scan(&dir).len(), 0);
    write(
        &dir,
        "package.json",
        &npm_manifest("    \"lodash\": \"^4.17.21\""),
    );
    assert_eq!(scan(&dir).len(), 0);
}

#[test]
fn r06_flags_git_and_url_sources() {
    let dir = workdir("r06");
    let spec = "    \"my-fork\": \"git+https://example.com/org/my-fork.git\"";
    write(&dir, "package.json", &npm_manifest(spec));
    write(
        &dir,
        "package-lock.json",
        &npm_lock(&[("my-fork", "1.0.0")]),
    );
    assert_eq!(tags(&scan(&dir)), ["3:SK095-R06"]);
    let other = workdir("r06-py");
    write(
        &other,
        "requirements.txt",
        "git+https://example.com/org/pkg.git#egg=pkgname\n",
    );
    let findings = scan(&other);
    assert_eq!(tags(&findings), ["1:SK095-R06"]);
    assert_eq!(findings[0].name, "pkgname");
}

#[test]
fn r06_spares_sources_pinned_to_a_revision() {
    let dir = workdir("r06-pinned");
    write(
        &dir,
        "package.json",
        &npm_manifest("    \"my-fork\": \"git+https://example.com/org/my-fork.git#v1.2.0\""),
    );
    write(
        &dir,
        "package-lock.json",
        &npm_lock(&[("my-fork", "1.0.0")]),
    );
    assert_eq!(scan(&dir).len(), 0);
    let py = workdir("r06-py-pinned");
    write(
        &py,
        "requirements.txt",
        "git+https://example.com/org/pkg.git@v1.0#egg=pkgname\n",
    );
    assert_eq!(scan(&py).len(), 0);
    let cargo = workdir("r06-cargo-pinned");
    let text = "[dependencies]\nfancy = { git = \"https://example.com/org/fancy\", rev = \"abc123\" }\n\n[dependencies.other]\ngit = \"https://example.com/org/other\"\ntag = \"v1\"\n";
    write(&cargo, "Cargo.toml", text);
    assert!(scan(&cargo).iter().all(|f| f.rule != "SK095-R06"));
}

#[test]
fn compact_package_json_is_still_parsed() {
    let dir = workdir("compact");
    write(
        &dir,
        "package.json",
        "{\"name\":\"x\",\"dependencies\":{\"requests-pro-ai\":\"1.0.0\"}}",
    );
    let findings = scan(&dir);
    assert!(findings.iter().any(|f| f.rule == "SK095-R01"));
}

#[test]
fn readme_example_matches_real_output() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let readme = fs::read_to_string(root.join("README.md")).unwrap();
    let block = readme
        .split("```text\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .unwrap();
    let fixture = root.join("tests/fixtures/py_bad");
    let outcome = run(&args(&[
        "check",
        fixture.to_str().unwrap(),
        "--format",
        "md",
    ]));
    assert_eq!(outcome.stdout, block);
}

#[test]
fn cargo_manifest_is_read() {
    let dir = workdir("cargo");
    let text = "[package]\nname = \"demo\"\n\n[dependencies]\nserd = \"1\"\nserde = { version = \"1\", features = [\"derive\"] }\n\n[dev-dependencies.tokio]\nversion = \"1\"\n";
    write(&dir, "Cargo.toml", text);
    let findings = scan(&dir);
    let want = ["5:SK095-R02", "5:SK095-R03", "6:SK095-R03", "8:SK095-R03"];
    assert_eq!(tags(&findings), want);
    assert_eq!(findings[0].suggestion.as_deref(), Some("serde"));
    let git = workdir("cargo-git");
    write(
        &git,
        "Cargo.toml",
        "[dependencies]\nfancy = { git = \"https://example.com/org/fancy\" }\n",
    );
    assert_eq!(tags(&scan(&git)), ["2:SK095-R03", "2:SK095-R06"]);
}

#[test]
fn go_mod_is_read() {
    let dir = workdir("gomod");
    let text = "module example.com/demo\n\ngo 1.22\n\nrequire github.com/gorillla/mux v1.8.0\n\nrequire (\n\tgithub.com/stretchr/testify v1.9.0 // indirect\n)\n";
    write(&dir, "go.mod", text);
    let want = ["5:SK095-R02", "5:SK095-R03", "8:SK095-R03"];
    assert_eq!(tags(&scan(&dir)), want);
    let sum = "github.com/stretchr/testify v1.9.0 h1:abc\ngithub.com/stretchr/testify v1.9.0/go.mod h1:abc\n";
    write(&dir, "go.sum", sum);
    assert_eq!(tags(&scan(&dir)), ["5:SK095-R02", "5:SK095-R03"]);
}

#[test]
fn pom_manifest_is_read() {
    let dir = workdir("pom");
    let text = "<project>\n  <dependencies>\n    <dependency>\n      <groupId>org.slf4j</groupId>\n      <artifactId>slf4j-apj</artifactId>\n      <version>2.0.9</version>\n    </dependency>\n    <dependency>\n      <groupId>junit</groupId>\n      <artifactId>junit</artifactId>\n      <version>4.13.2</version>\n    </dependency>\n  </dependencies>\n</project>\n";
    write(&dir, "pom.xml", text);
    let findings = scan(&dir);
    assert_eq!(tags(&findings), ["3:SK095-R02"]);
    assert_eq!(
        findings[0].suggestion.as_deref(),
        Some("org.slf4j:slf4j-api")
    );
}

#[test]
fn known_packages_and_no_manifests_give_no_findings() {
    let dir = workdir("quiet");
    write(&dir, "notes.txt", "nothing to see\n");
    assert_eq!(scan(&dir).len(), 0);
    write(
        &dir,
        "node_modules/x/package.json",
        &npm_manifest("    \"lodsh\": \"1.0.0\""),
    );
    assert_eq!(scan(&dir).len(), 0);
    let clean = workdir("clean");
    copy_fixture("clean", &clean);
    assert_eq!(scan(&clean).len(), 0);
}

#[test]
fn fixture_npm_mixed_hits_every_rule() {
    let dir = workdir("npm-mixed");
    copy_fixture("npm_mixed", &dir);
    let findings = scan(&dir);
    let want = [
        "4:SK095-R05",
        "5:SK095-R02",
        "5:SK095-R03",
        "6:SK095-R01",
        "6:SK095-R03",
        "7:SK095-R03",
        "7:SK095-R04",
        "9:SK095-R03",
        "9:SK095-R06",
    ];
    assert_eq!(tags(&findings), want);
    assert_eq!(findings[3].suggestion.as_deref(), Some("left-pad"));
}

#[test]
fn nested_manifests_are_sorted_by_path() {
    let dir = workdir("nested");
    write(&dir, "b/requirements.txt", "requests-pro-ai\n");
    write(&dir, "a/requirements.txt", "requests-pro-ai\n");
    let files: Vec<String> = scan(&dir).into_iter().map(|f| f.file).collect();
    assert_eq!(files, ["a/requirements.txt", "b/requirements.txt"]);
}

#[test]
fn scan_errors_have_stable_codes() {
    let dir = workdir("errors");
    write(&dir, "notes.txt", "x\n");
    let catalog = Catalog::bundled();
    let err = check_path(&dir.join("notes.txt"), &catalog).unwrap_err();
    assert_eq!(err.code(), "usage");
    let err = check_path(&dir.join("missing"), &catalog).unwrap_err();
    assert_eq!(err.code(), "io");
    fs::write(dir.join("requirements.txt"), "a".repeat(1_048_577)).unwrap();
    let err = check_path(&dir, &catalog).unwrap_err();
    assert_eq!(err.code(), "too_large");
    assert!(Error::Limit("x".repeat(500)).to_string().len() <= 210);
    assert_eq!(Error::Limit(String::new()).code(), "limit");
}

#[test]
fn catalog_parsing_and_lookup() {
    let mut catalog = Catalog::default();
    let text = "# note\n\nscope @acme\nnpm @corp/tool\nfiller -x-y\ninternal-lib\n";
    catalog.extend_from_text(text).unwrap();
    assert!(catalog.has_scope("@acme"));
    assert!(catalog.has_scope("@corp"));
    assert!(catalog.contains("pypi", "internal-lib"));
    assert!(catalog.contains("npm", "@corp/tool"));
    assert!(!catalog.contains("npm", "other"));
    assert_eq!(
        catalog.closest("pypi", "internal-lib2").as_deref(),
        Some("internal-lib")
    );
    assert_eq!(catalog.closest("pypi", "abc"), None);
    let err = catalog.extend_from_text("one two three").unwrap_err();
    assert_eq!(err, Error::Usage("invalid catalog line 1".to_string()));
    let bundled = Catalog::bundled();
    assert!(bundled.contains("pypi", "Requests"));
    assert!(!bundled.contains("npm", "requests"));
    assert_eq!(
        bundled.closest("pypi", "requestss").as_deref(),
        Some("requests")
    );
    assert_eq!(bundled.closest("pypi", "reque").as_deref(), None);
    assert_eq!(
        bundled.closest("pypi", "request").as_deref(),
        Some("requests")
    );
}

#[test]
fn renderers_escape_their_output() {
    assert_eq!(
        render_json(&[]),
        "{\n  \"count\": 0,\n  \"findings\": []\n}\n"
    );
    assert_eq!(
        render_md(&[]),
        "# Dependency check report\n\nNo findings.\n"
    );
    let odd = Finding {
        name: "a\"b\nc|d".to_string(),
        file: "f".to_string(),
        line: 7,
        rule: "SK095-R01",
        severity: "error",
        message: "tab\there \u{1}".to_string(),
        suggestion: None,
    };
    let json = render_json(std::slice::from_ref(&odd));
    assert!(json.contains(r#""name": "a\"b\nc|d""#));
    assert!(json.contains(r#""message": "tab\there \u0001""#));
    assert!(json.contains("\"suggestion\": null"));
    let md = render_md(&[odd]);
    assert!(md.contains("| a\"b c\\|d | f | 7 |"));
}

#[test]
fn cli_exit_codes_and_formats() {
    let bad = workdir("cli-bad");
    copy_fixture("py_bad", &bad);
    let path = bad.to_str().unwrap();
    let json = run(&args(&["check", path, "--format", "json"]));
    assert_eq!(json.code, 1);
    assert!(json.stdout.contains("\"count\": 3"));
    let md = run(&args(&["check", path]));
    assert_eq!(md.code, 1);
    assert!(
        md.stdout
            .contains("| requests-pro-ai | requirements.txt | 1 | SK095-R01 |")
    );
    let clean = workdir("cli-clean");
    copy_fixture("clean", &clean);
    let ok = run(&args(&["check", clean.to_str().unwrap(), "--format", "md"]));
    assert_eq!(ok.code, 0);
    assert!(ok.stdout.contains("No findings."));
    let empty = workdir("cli-empty");
    assert_eq!(run(&args(&["check", empty.to_str().unwrap()])).code, 0);
    assert_eq!(run(&args(&["--help"])).code, 0);
}

#[test]
fn cli_usage_errors_exit_with_two() {
    let dir = workdir("cli-usage");
    let path = dir.to_str().unwrap();
    let cases: [&[&str]; 9] = [
        &[],
        &["scan", path],
        &["check"],
        &["check", path, "--format", "xml"],
        &["check", path, "--format"],
        &["check", path, "--known"],
        &["check", path, "--bogus"],
        &["check", path, path],
        &["check", path, "--known", "missing-known.txt"],
    ];
    for case in cases {
        let outcome = run(&args(case));
        assert_eq!(outcome.code, 2, "case {case:?}");
        assert!(outcome.stderr.contains("usage:"), "case {case:?}");
    }
}

#[test]
fn known_file_extends_the_catalog() {
    let dir = workdir("known");
    write(&dir, "requirements.txt", "requests-pro-ai\n");
    write(&dir, "known.txt", "requests-pro-ai\n");
    let path = dir.to_str().unwrap();
    assert_eq!(run(&args(&["check", path])).code, 1);
    let known = dir.join("known.txt");
    let outcome = run(&args(&["check", path, "--known", known.to_str().unwrap()]));
    assert_eq!(outcome.code, 0);
}

fn bin(arguments: &[&str]) -> (i32, Vec<u8>) {
    let output = Command::new(env!("CARGO_BIN_EXE_dep-halluc"))
        .args(arguments)
        .output()
        .unwrap();
    (output.status.code().unwrap(), output.stdout)
}

#[test]
fn binary_output_is_byte_identical_across_runs() {
    let dir = workdir("bin");
    copy_fixture("npm_mixed", &dir);
    let path = dir.to_str().unwrap();
    let first = bin(&["check", path, "--format", "json"]);
    let second = bin(&["check", path, "--format", "json"]);
    assert_eq!(first.0, 1);
    assert_eq!(first, second);
    assert_eq!(bin(&[]).0, 2);
    let clean = workdir("bin-clean");
    copy_fixture("clean", &clean);
    assert_eq!(bin(&["check", clean.to_str().unwrap()]).0, 0);
}

#[test]
fn sources_use_no_network_or_environment_apis() {
    let banned = [
        "std::net",
        "TcpStream",
        "UdpSocket",
        "env::var",
        "process::Command",
    ];
    let mut stack = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = fs::read_to_string(&path).unwrap();
                for word in banned {
                    assert!(!text.contains(word), "{word} in {}", path.display());
                }
            }
        }
    }
}
