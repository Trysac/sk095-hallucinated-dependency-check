//! Renders findings as JSON or Markdown. The output depends only on the findings.

use std::fmt::Write;

use crate::check::Finding;

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Renders the findings as JSON: `count` and a `findings` array, one object per line.
#[must_use]
pub fn render_json(findings: &[Finding]) -> String {
    let mut out = String::from("{\n");
    let _ = writeln!(out, "  \"count\": {},", findings.len());
    out.push_str("  \"findings\": [");
    for (index, f) in findings.iter().enumerate() {
        out.push_str(if index == 0 { "\n" } else { ",\n" });
        let hint = f
            .suggestion
            .as_deref()
            .map_or_else(|| "null".to_string(), json_string);
        let _ = write!(
            out,
            "    {{\"name\": {}, \"file\": {}, \"line\": {}, \"rule\": {}, \"severity\": {}, \"message\": {}, \"suggestion\": {}}}",
            json_string(&f.name),
            json_string(&f.file),
            f.line,
            json_string(f.rule),
            json_string(f.severity),
            json_string(&f.message),
            hint,
        );
    }
    out.push_str(if findings.is_empty() {
        "]\n}\n"
    } else {
        "\n  ]\n}\n"
    });
    out
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\n', '\r'], " ")
}

/// Renders the findings as a Markdown report with one table row per finding.
#[must_use]
pub fn render_md(findings: &[Finding]) -> String {
    let mut out = String::from("# Dependency check report\n\n");
    if findings.is_empty() {
        out.push_str("No findings.\n");
        return out;
    }
    let _ = writeln!(out, "{} finding(s).\n", findings.len());
    out.push_str("| Name | File | Line | Rule | Severity | Suggestion | Message |\n");
    out.push_str("|---|---|---|---|---|---|---|\n");
    for f in findings {
        let hint = f.suggestion.as_deref().unwrap_or("-");
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} |",
            cell(&f.name),
            cell(&f.file),
            f.line,
            f.rule,
            f.severity,
            cell(hint),
            cell(&f.message),
        );
    }
    out
}
