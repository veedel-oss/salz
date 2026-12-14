//! Rules about the file name.

use std::path::Path;

use crate::rule::{Check, FileType, Rule, Severity};

pub(crate) const SLS_EXTENSION: Rule = Rule {
    id: "205",
    short: "Use \".sls\" as a Salt State file extension",
    description: "Salt State files should have the \".sls\" extension",
    tags: &["formatting"],
    severity: Severity::Medium,
    file_types: &[],
    check: Check::Path(wrong_extension),
};

pub(crate) const SLS_FILE_NAME: Rule = Rule {
    id: "214",
    short: "SLS file with a period in the name (besides the suffix period) can not be referenced",
    description: "SLS file with a period in the name (besides the suffix period) can not be referenced",
    tags: &["formatting"],
    severity: Severity::High,
    file_types: &[FileType::Sls],
    check: Check::Path(dotted_name),
};

/// Anything but `.sls` (case-sensitive, like Salt), except Jinja templates:
/// they are not state files (deliberate difference from salt-lint).
fn wrong_extension(path: &Path) -> bool {
    path.extension().is_none_or(|e| e != "sls") && FileType::from_path(path) != FileType::Jinja
}

/// More than one period in the file name: Salt cannot reference it as an SLS.
fn dotted_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.matches('.').count() >= 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_205_cases() {
        for bad in [
            "state.SLS",
            "state.yml",
            "test-extension-failure",
            "notes.txt",
            "dir.sls/state",
        ] {
            assert!(wrong_extension(Path::new(bad)), "{bad}");
        }
        for good in [
            "init.sls",
            "dir/a.b.sls",
            "macros.jinja",
            "t.j2",
            "t.jinja2",
            "T.JINJA",
        ] {
            assert!(!wrong_extension(Path::new(good)), "{good}");
        }
    }

    #[test]
    fn rule_214_cases() {
        for bad in [
            "a.b.sls",
            "dir/many.dots.here.sls",
            "test-extension-failure.extra.sls",
        ] {
            assert!(dotted_name(Path::new(bad)), "{bad}");
        }
        for good in ["init.sls", "my.dir/init.sls", "a_b.sls"] {
            assert!(!dotted_name(Path::new(good)), "{good}");
        }
    }
}
