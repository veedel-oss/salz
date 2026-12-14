//! Whitespace and line-format rules.

use std::sync::LazyLock;

use regex::Regex;

use crate::rule::{Check, FileType, Rule, Severity};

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

pub(crate) const NO_TABS: Rule = Rule {
    id: "203",
    short: "Most files should not contain tabs",
    description: "Tabs can cause unexpected display issues, use spaces",
    tags: &["formatting"],
    severity: Severity::Low,
    file_types: &[FileType::Sls],
    check: Check::Line(has_tab),
};

pub(crate) const LINE_TOO_LONG: Rule = Rule {
    id: "204",
    short: "Lines should be no longer than 160 chars",
    description: "Long lines make code harder to read and code review more difficult",
    tags: &["formatting"],
    severity: Severity::VeryLow,
    file_types: &[],
    check: Check::Line(too_long),
};

pub(crate) const IRREGULAR_SPACES: Rule = Rule {
    id: "212",
    short: "Most files should not contain irregular spaces",
    description: "Irregular spaces can cause unexpected display issues, use spaces",
    tags: &["formatting"],
    severity: Severity::Low,
    file_types: &[],
    check: Check::Line(has_irregular_space),
};

/// Maximum line length in characters (Unicode scalar values).
const MAX_LINE_LENGTH: usize = 160;

/// The characters salt-lint treats as irregular spaces.
const IRREGULAR: &[char] = &[
    '\u{000B}', '\u{000C}', '\u{00A0}', '\u{0085}', '\u{1680}', '\u{180E}', '\u{FEFF}', '\u{2000}',
    '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}', '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}',
    '\u{2009}', '\u{200A}', '\u{200B}', '\u{2028}', '\u{2029}', '\u{202F}', '\u{205F}', '\u{3000}',
];

fn has_tab(line: &str) -> bool {
    line.contains('\t')
}

fn too_long(line: &str) -> bool {
    line.chars().count() > MAX_LINE_LENGTH
}

/// [`IRREGULAR`] as a character class; much faster than a `&[char]` search.
static IRREGULAR_CLASS: LazyLock<Regex> = LazyLock::new(|| {
    let class: String = IRREGULAR
        .iter()
        .map(|c| format!("\\x{{{:X}}}", *c as u32))
        .collect();
    Regex::new(&format!("[{class}]")).unwrap()
});

fn has_irregular_space(line: &str) -> bool {
    IRREGULAR_CLASS.is_match(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_anywhere() {
        assert!(has_tab("\tfile.managed:"));
        assert!(has_tab("  - contents: \"a\tb\""));
        assert!(!has_tab("    - name: x"));
    }

    #[test]
    fn length_counts_characters_not_bytes() {
        assert!(!too_long(&format!("a: {}", "x".repeat(157))));
        assert!(too_long(&format!("a: {}", "x".repeat(158))));
        assert!(!too_long(&format!("a: {}", "ä".repeat(157))));
        assert!(too_long(&format!("a: {}", "ä".repeat(158))));
    }

    #[test]
    fn every_irregular_space_is_flagged() {
        for c in IRREGULAR {
            assert!(
                has_irregular_space(&format!("a:{c}1")),
                "U+{:04X}",
                *c as u32
            );
        }
        assert_eq!(IRREGULAR.len(), 24);
        assert!(!has_irregular_space("a: 1\t"));
    }
}
