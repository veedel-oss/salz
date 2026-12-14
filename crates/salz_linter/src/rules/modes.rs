//! File modes and octal-looking numbers.

use std::sync::LazyLock;

use regex::Regex;

use crate::rule::{Check, FileType, Rule, Severity};

pub(crate) const MODE_QUOTATION: Rule = Rule {
    id: "207",
    short: "File modes should always be encapsulated in quotation marks",
    description: "File modes should always be encapsulated in quotation marks",
    tags: &["formatting"],
    severity: Severity::High,
    file_types: &[FileType::Sls],
    check: Check::Line(mode_unquoted),
};

pub(crate) const MODE_LEADING_ZERO: Rule = Rule {
    id: "208",
    short: "File modes should always contain a leading zero",
    description: "File modes should always contain a leading zero",
    tags: &["formatting"],
    severity: Severity::Low,
    file_types: &[FileType::Sls],
    check: Check::Line(mode_without_leading_zero),
};

pub(crate) const OCTAL_VALUE: Rule = Rule {
    id: "210",
    short: "Numbers that start with '0' should always be encapsulated in quotation marks",
    description: "Numbers that start with '0' should always be encapsulated in quotation marks",
    tags: &["formatting"],
    severity: Severity::High,
    file_types: &[FileType::Sls],
    check: Check::Line(unquoted_octal),
};

/// An unquoted 3–4 digit mode, or a mode quoted on one side only.
static MODE_UNQUOTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"^\s+- (?:dir_|file_)?mode: (?:(\d{3,4})(?:['"]|\s|$)|(['"]\d{3,4}(?:[^\d'"]|$)))"#,
    )
    .unwrap()
});

/// A mode of exactly three digits, quoted or not.
static MODE_THREE_DIGITS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s+- (?:dir_|file_)?mode: ['"]?([0-9]{3})(?:['"\s]|$)"#).unwrap()
});

/// salt-lint: `^[^:]+:\s{0,}0[0-9]{1,}\s{0,}((?={#)|(?=#)|(?=$))`. The lookahead
/// becomes a trailing group; group 1 is what Python's match text would be.
static OCTAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([^:]+:\s*0[0-9]+\s*)(?:\{#|#|$)").unwrap());

/// Time values such as `Sun 18:00` or `T08:00` are not octal numbers.
static TIME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ T]\d\d:\d\d(?:[: ]|$)").unwrap());

fn mode_unquoted(line: &str) -> bool {
    MODE_UNQUOTED.is_match(line)
}

fn mode_without_leading_zero(line: &str) -> bool {
    MODE_THREE_DIGITS.is_match(line)
}

fn unquoted_octal(line: &str) -> bool {
    OCTAL.captures(line).is_some_and(|c| !TIME.is_match(&c[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_207_cases() {
        for line in [
            "    - mode: 0700",
            "    - file_mode: 0660",
            "    - dir_mode: 755",
            "    - mode: \"0700",
            "    - file_mode: '0660",
            "    - dir_mode: 0775\"",
            "    - mode: 644 # c",
        ] {
            assert!(mode_unquoted(line), "{line}");
        }
        for line in [
            "    - mode: '0700'",
            "    - mode: \"0644\"",
            "    - mode: {{ mode }}",
            "    - mode: 802.3ad",
            "    - mode: 12345",
            "mode: 0700",
            "    - name: 0700",
        ] {
            assert!(!mode_unquoted(line), "{line}");
        }
    }

    #[test]
    fn rule_208_cases() {
        for line in [
            "    - mode: 600",
            "    - file_mode: '660'",
            "    - dir_mode: \"775\"",
            "    - mode: 644 ",
        ] {
            assert!(mode_without_leading_zero(line), "{line}");
        }
        for line in [
            "    - mode: '0700'",
            "    - mode: 0644",
            "    - mode: 802.3ad",
            "    - mode: 6000",
        ] {
            assert!(!mode_without_leading_zero(line), "{line}");
        }
    }

    #[test]
    fn rule_210_cases() {
        for line in [
            "    - file_mode: 00",
            "    - dir_mode: 0700",
            "    - file_mode: 00 # COMMENT",
            "    - dir_mode:0700{# JINJA COMMENT #}",
            "  umask: 022",
            "  umask: 022  ",
        ] {
            assert!(unquoted_octal(line), "{line}");
        }
        for line in [
            "    - file_mode: 0",
            "    - dir_mode: '0775'",
            "    - name: 000-default",
            "    - mac: 05:f2:d3:1b:2e:4c",
            "  version: 0.1",
            "  start: 08:30",
            "        oncalendar=Sun 18:00",
            "  at: 2020-01-01T08:00",
            "  - minute: 0700x",
        ] {
            assert!(!unquoted_octal(line), "{line}");
        }
    }
}
