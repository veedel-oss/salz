//! Whitespace and line-format rules.

use crate::rule::{Check, Rule, Severity};

pub(crate) const TRAILING_WHITESPACE: Rule = Rule {
    id: "201",
    short: "Trailing whitespace",
    description: "There should not be any trailing whitespace",
    tags: &["formatting"],
    severity: Severity::Info,
    file_types: &[],
    check: Check::Line(trailing_whitespace),
};

fn trailing_whitespace(line: &str) -> bool {
    line.trim_end() != line
}
