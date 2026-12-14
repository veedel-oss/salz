//! Rule engine and rules of the salz SaltStack linter.
//!
//! The engine is pure: callers pass a path and the file's text and get the
//! findings of the enabled rules back. Reading files, configuration and rule
//! selection live in `salz_workspace`.

mod noqa;
mod registry;
mod rule;
mod rules;
mod source;

use std::path::Path;

pub use noqa::Noqa;
pub use registry::{all_rules, find_rule};
pub use rule::{Check, FileType, Rule, Severity, Span};
pub use source::Source;

/// One problem found in a file.
#[derive(Debug, Clone)]
pub struct Finding {
    pub rule: &'static Rule,
    /// 1-based line number.
    pub line: usize,
    /// The text of that line.
    pub source_line: String,
}

/// Lint `text` (the contents of `path`) with the `enabled` rules.
///
/// Rules that do not apply to the file's type are skipped. Findings are
/// sorted by line, then rule ID.
pub fn lint(path: &Path, text: &str, enabled: &[&'static Rule]) -> Vec<Finding> {
    let file_type = FileType::from_path(path);
    let source = Source::new(text);
    let lines = source.lines();
    let mut findings = Vec::new();
    let mut push = |rule: &'static Rule, line: usize| {
        let source_line = lines.get(line - 1).cloned().unwrap_or_default();
        findings.push(Finding {
            rule,
            line,
            source_line,
        });
    };

    for &rule in enabled.iter().filter(|r| r.applies_to(file_type)) {
        match rule.check {
            Check::Line(check) => {
                for line in matching_lines(lines, rule.id, check) {
                    push(rule, line);
                }
            }
            Check::LineRaw(check) => {
                for line in matching_lines(source.raw_blanked_lines(), rule.id, check) {
                    push(rule, line);
                }
            }
            Check::Text(check) => {
                for span in check(&source) {
                    let suppressed = (span.first..=span.last)
                        .filter_map(|n| lines.get(n - 1))
                        .any(|l| noqa::line_suppresses(l, rule.id));
                    if !suppressed {
                        push(rule, span.line);
                    }
                }
            }
            Check::Path(check) => {
                if check(path) {
                    push(rule, 1);
                }
            }
        }
    }
    findings.sort_by(|a, b| (a.line, a.rule.id).cmp(&(b.line, b.rule.id)));
    findings
}

/// 1-based numbers of the lines `check` flags, skipping comment lines and
/// lines whose `# noqa` suppresses `id`.
fn matching_lines(lines: &[String], id: &str, check: fn(&str) -> bool) -> Vec<usize> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| !line.trim_start().starts_with('#'))
        .filter(|(_, line)| !noqa::line_suppresses(line, id))
        .filter(|(_, line)| check(line))
        .map(|(i, _)| i + 1)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: &str) -> &'static Rule {
        find_rule(id).unwrap()
    }

    fn lines_of(findings: &[Finding]) -> Vec<(usize, &str)> {
        findings.iter().map(|f| (f.line, f.rule.id)).collect()
    }

    #[test]
    fn comment_lines_skipped_by_line_rules() {
        let text = "# trailing \n  # indented trailing \na: 1 \n";
        let found = lint(Path::new("a.sls"), text, &[rule("201")]);
        assert_eq!(lines_of(&found), [(3, "201")]);
    }

    #[test]
    fn noqa_suppresses_line_finding() {
        let text = "a: 1 # noqa: 201 \nb: 2 # noqa \nc: 3 # noqa: 204 \n";
        let found = lint(Path::new("a.sls"), text, &[rule("201")]);
        assert_eq!(lines_of(&found), [(3, "201")]);
    }

    #[test]
    fn finding_carries_source_line() {
        let found = lint(Path::new("a.sls"), "x\ny \n", &[rule("201")]);
        assert_eq!(found[0].source_line, "y ");
    }

    #[test]
    fn rule_201_flags_trailing_space_and_tab() {
        let text = "a: 1 \nb: 2\t\nc: 3\n  \n";
        let found = lint(Path::new("a.sls"), text, &[rule("201")]);
        assert_eq!(lines_of(&found), [(1, "201"), (2, "201"), (4, "201")]);
    }

    #[test]
    fn rule_201_ignores_crlf() {
        let found = lint(Path::new("a.sls"), "a: 1\r\nb: 2\r\n", &[rule("201")]);
        assert!(found.is_empty());
    }

    #[test]
    fn rule_201_runs_on_any_file_type() {
        let found = lint(Path::new("notes.txt"), "a \n", &[rule("201")]);
        assert_eq!(lines_of(&found), [(1, "201")]);
    }

    #[test]
    fn path_rule_on_empty_file() {
        let found = lint(Path::new("state.yml"), "", &[rule("205")]);
        assert_eq!(lines_of(&found), [(1, "205")]);
        assert_eq!(found[0].source_line, "");
    }

    #[test]
    fn path_rule_ignores_noqa() {
        let found = lint(Path::new("a.b.sls"), "a: 1  # noqa\n", &[rule("214")]);
        assert_eq!(lines_of(&found), [(1, "214")]);
    }

    #[test]
    fn very_long_line_is_fast() {
        let text = format!("a: {}\n", "x{{y".repeat(2_500_000));
        let start = std::time::Instant::now();
        let _ = lint(
            Path::new("a.sls"),
            &text,
            all_rules().iter().collect::<Vec<_>>().as_slice(),
        );
        assert!(start.elapsed().as_secs_f64() < 1.0, "{:?}", start.elapsed());
    }
}
