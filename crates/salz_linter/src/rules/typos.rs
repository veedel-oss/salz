//! Common typos in requisite names.

use std::sync::LazyLock;

use regex::Regex;

use crate::rule::{Check, FileType, Rule, Severity};

pub(crate) const ONCHANGES_TYPO: Rule = Rule {
    id: "216",
    short: "\"onchange\" looks like a typo. Did you mean \"onchanges\"?",
    description: "\"onchange\" looks like a typo. Did you mean \"onchanges\"?",
    tags: &["formatting"],
    severity: Severity::Low,
    file_types: &[FileType::Sls],
    check: Check::Line(onchanges_typo),
};

pub(crate) const REQUIRE_TYPO: Rule = Rule {
    id: "217",
    short: "\"requires\" looks like a typo. Did you mean \"require\"?",
    description: "\"requires\" looks like a typo. Did you mean \"require\"?",
    tags: &["formatting"],
    severity: Severity::Low,
    file_types: &[FileType::Sls],
    check: Check::Line(require_typo),
};

static ONCHANGES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s+- (on_?change(|_in|_any)|on_changes(|_in|_any)):").unwrap());

static REQUIRES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s+- requires(|_in|_any):").unwrap());

fn onchanges_typo(line: &str) -> bool {
    ONCHANGES.is_match(line)
}

fn require_typo(line: &str) -> bool {
    REQUIRES.is_match(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_216_cases() {
        for typo in [
            "onchange",
            "onchange_in",
            "onchange_any",
            "on_change",
            "on_change_in",
            "on_change_any",
            "on_changes",
            "on_changes_in",
            "on_changes_any",
        ] {
            assert!(onchanges_typo(&format!("    - {typo}:")), "{typo}");
        }
        for ok in ["onchanges", "onchanges_in", "onchanges_any"] {
            assert!(!onchanges_typo(&format!("    - {ok}:")), "{ok}");
        }
    }

    #[test]
    fn rule_217_cases() {
        for typo in ["requires", "requires_in", "requires_any"] {
            assert!(require_typo(&format!("    - {typo}:")), "{typo}");
        }
        for ok in ["require", "require_in", "require_any", "requires_all"] {
            assert!(!require_typo(&format!("    - {ok}:")), "{ok}");
        }
        assert!(!require_typo("- requires:"), "needs indentation");
    }
}
