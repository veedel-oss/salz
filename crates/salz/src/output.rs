//! Printing findings.

use std::io::{self, Write};

use salz_linter::Finding;

/// A finding together with the path it was found in, as shown to the user.
pub struct Reported {
    pub path: String,
    pub finding: Finding,
}

/// How to print text output.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    pub color: bool,
    pub summary: bool,
}

const BOLD: &str = "\x1b[1m";
const RED: &str = "\x1b[31m";
const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";

/// The rule's short description, followed by the finding's detail if any.
fn message(finding: &Finding) -> String {
    match &finding.detail {
        Some(detail) => format!("{}: {detail}", finding.rule.short),
        None => finding.rule.short.to_owned(),
    }
}

/// `path:line: ID [SEVERITY] message` per finding, then a summary line.
pub fn write_text(out: &mut impl Write, reported: &[Reported], style: Style) -> io::Result<()> {
    let paint = |code: &'static str| if style.color { code } else { "" };
    let (bold, red, dim, reset) = (paint(BOLD), paint(RED), paint(DIM), paint(RESET));
    for r in reported {
        let rule = r.finding.rule;
        writeln!(
            out,
            "{bold}{}:{}:{reset} {red}{}{reset} {dim}[{}]{reset} {}",
            r.path,
            r.finding.line,
            rule.id,
            rule.severity,
            message(&r.finding)
        )?;
    }
    if !style.summary {
        return Ok(());
    }
    match reported.len() {
        0 => Ok(()),
        1 => writeln!(out, "Found 1 problem."),
        n => writeln!(out, "Found {n} problems."),
    }
}

/// A JSON array with salt-lint's keys: `id`, `message`, `filename`,
/// `linenumber`, `line`, `severity`.
pub fn write_json(out: &mut impl Write, reported: &[Reported]) -> io::Result<()> {
    let items: Vec<_> = reported
        .iter()
        .map(|r| {
            serde_json::json!({
                "id": r.finding.rule.id,
                "message": message(&r.finding),
                "filename": r.path,
                "linenumber": r.finding.line,
                "line": r.finding.source_line,
                "severity": r.finding.rule.severity.as_str(),
            })
        })
        .collect();
    serde_json::to_writer(&mut *out, &items)?;
    writeln!(out)
}
