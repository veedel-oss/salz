//! Rule metadata and the ways a rule can inspect a file.

use std::fmt;
use std::path::Path;

use salz_salt::StateRef;

use crate::VersionContext;
use crate::source::Source;

/// How severe a finding is; the levels and names are salt-lint's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Info,
    VeryLow,
    Low,
    Medium,
    High,
}

impl Severity {
    /// The upper-case name used in output, e.g. `VERY_LOW`.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Info => "INFO",
            Severity::VeryLow => "VERY_LOW",
            Severity::Low => "LOW",
            Severity::Medium => "MEDIUM",
            Severity::High => "HIGH",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The kind of file, decided by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileType {
    /// `.sls`
    Sls,
    /// `.jinja`, `.jinja2`, `.j2`
    Jinja,
    /// Anything else.
    Other,
}

impl FileType {
    /// Classify a path by its (case-insensitive) extension.
    pub fn from_path(path: &Path) -> Self {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        match ext.as_deref() {
            Some("sls") => FileType::Sls,
            Some("jinja" | "jinja2" | "j2") => FileType::Jinja,
            _ => FileType::Other,
        }
    }
}

/// A finding location produced by a whole-text check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// Line the finding is reported on (1-based).
    pub line: usize,
    /// First line of the matched section; a `# noqa` anywhere in
    /// `first..=last` suppresses the finding.
    pub first: usize,
    /// Last line of the matched section.
    pub last: usize,
}

/// How a rule looks at a file.
#[derive(Clone, Copy)]
pub enum Check {
    /// Called for every line that is not a comment line; at most one finding per line.
    Line(fn(&str) -> bool),
    /// Like [`Check::Line`], but on the text with Jinja raw blocks blanked out.
    LineRaw(fn(&str) -> bool),
    /// Called once with the whole file.
    Text(fn(&Source) -> Vec<Span>),
    /// Called with the file path; a finding is reported on line 1.
    Path(fn(&Path) -> bool),
    /// Called for every state of the rendered file; runs only when a Salt
    /// version is configured.
    States(fn(&StateRef, &VersionContext) -> Option<StateIssue>),
}

/// A problem with one state, found by a [`Check::States`] rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateIssue {
    /// Explanation appended to the rule's short description.
    pub detail: String,
    /// Report on the function's line (short form: `- function`) rather than
    /// the module's.
    pub at_function: bool,
}

/// A lint rule.
pub struct Rule {
    /// Rule ID, e.g. `"201"`.
    pub id: &'static str,
    /// One-line description, used as the finding message.
    pub short: &'static str,
    /// Longer description.
    pub description: &'static str,
    pub tags: &'static [&'static str],
    pub severity: Severity,
    /// File types the rule runs on; empty means every file.
    pub file_types: &'static [FileType],
    pub check: Check,
}

impl Rule {
    /// Whether the rule runs on files of this type.
    pub fn applies_to(&self, file_type: FileType) -> bool {
        self.file_types.is_empty() || self.file_types.contains(&file_type)
    }

    /// Whether `name` is this rule's ID or one of its tags.
    pub fn matches_selector(&self, name: &str) -> bool {
        self.id == name || self.tags.contains(&name)
    }
}

impl fmt::Debug for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rule")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_names_match_salt_lint() {
        let names: Vec<_> = [
            Severity::Info,
            Severity::VeryLow,
            Severity::Low,
            Severity::Medium,
            Severity::High,
        ]
        .iter()
        .map(|s| s.as_str())
        .collect();
        assert_eq!(names, ["INFO", "VERY_LOW", "LOW", "MEDIUM", "HIGH"]);
    }

    #[test]
    fn file_type_by_extension() {
        for (path, expected) in [
            ("a.sls", FileType::Sls),
            ("dir/a.SLS", FileType::Sls),
            ("a.jinja", FileType::Jinja),
            ("a.jinja2", FileType::Jinja),
            ("a.J2", FileType::Jinja),
            ("a.yml", FileType::Other),
            ("Makefile", FileType::Other),
            ("a.sls.bak", FileType::Other),
        ] {
            assert_eq!(FileType::from_path(Path::new(path)), expected, "{path}");
        }
    }
}
