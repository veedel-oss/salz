//! Printing findings.

use std::io::{self, Write};

use salz_linter::Finding;

/// A finding together with the path it was found in, as shown to the user.
pub struct Reported {
    pub path: String,
    pub finding: Finding,
}

/// `path:line: ID [SEVERITY] message` per finding, then a summary line.
pub fn write_text(out: &mut impl Write, reported: &[Reported]) -> io::Result<()> {
    for r in reported {
        let rule = r.finding.rule;
        writeln!(
            out,
            "{}:{}: {} [{}] {}",
            r.path, r.finding.line, rule.id, rule.severity, rule.short
        )?;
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
                "message": r.finding.rule.short,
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
