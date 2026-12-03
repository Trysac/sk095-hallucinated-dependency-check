//! The command line logic behind `dep-halluc`, kept in the library so tests can call it.

use std::path::PathBuf;

use crate::Error;
use crate::catalog::Catalog;
use crate::check::{check_path, read_capped};
use crate::render::{render_json, render_md};

/// The usage text printed on `--help` and after a usage error.
pub const USAGE: &str = "usage: dep-halluc check <path> [--known known.txt] [--format json|md]\n";

/// The result of one command: exit code and the text for each stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Process exit code: 0 no findings, 1 findings, 2 usage or read error.
    pub code: i32,
    /// Text for standard output.
    pub stdout: String,
    /// Text for standard error.
    pub stderr: String,
}

struct Options {
    path: PathBuf,
    known: Option<PathBuf>,
    json: bool,
}

fn usage(text: &str) -> Error {
    Error::Usage(text.to_string())
}

fn parse_args(args: &[String]) -> Result<Options, Error> {
    let mut iter = args.iter();
    if iter.next().map(String::as_str) != Some("check") {
        return Err(usage("expected the command check"));
    }
    let mut path = None;
    let mut known = None;
    let mut json = false;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--known" => {
                let value = iter.next().ok_or_else(|| usage("--known needs a file"))?;
                known = Some(PathBuf::from(value));
            }
            "--format" => match iter.next().map(String::as_str) {
                Some("json") => json = true,
                Some("md") => json = false,
                _ => return Err(usage("--format must be json or md")),
            },
            flag if flag.starts_with("--") => {
                return Err(Error::Usage(format!("unknown option {flag}")));
            }
            other => {
                if path.is_some() {
                    return Err(usage("only one <path> is accepted"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage("missing <path>"))?;
    Ok(Options { path, known, json })
}

fn execute(args: &[String]) -> Result<(i32, String), Error> {
    let options = parse_args(args)?;
    let mut catalog = Catalog::bundled();
    if let Some(known) = &options.known {
        catalog.extend_from_text(&read_capped(known)?)?;
    }
    let findings = check_path(&options.path, &catalog)?;
    let body = if options.json {
        render_json(&findings)
    } else {
        render_md(&findings)
    };
    Ok((i32::from(!findings.is_empty()), body))
}

/// Runs `dep-halluc` with the arguments after the program name. It reads only the files
/// named by the arguments and the manifests below the scanned path.
#[must_use]
pub fn run(args: &[String]) -> Outcome {
    if matches!(args.first().map(String::as_str), Some("--help" | "-h")) {
        return Outcome {
            code: 0,
            stdout: USAGE.to_string(),
            stderr: String::new(),
        };
    }
    match execute(args) {
        Ok((code, stdout)) => Outcome {
            code,
            stdout,
            stderr: String::new(),
        },
        Err(err) => Outcome {
            code: 2,
            stdout: String::new(),
            stderr: format!("error: {err}\n{USAGE}"),
        },
    }
}
