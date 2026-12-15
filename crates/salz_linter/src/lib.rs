//! Rule engine and rules of the salz SaltStack linter.
//!
//! The engine is pure: callers pass a path and the file's text and get the
//! findings of the enabled rules back. Reading files, configuration and rule
//! selection live in `salz_workspace`.

mod locate;
mod noqa;
mod registry;
mod rule;
mod rules;
mod source;
mod version;

use std::collections::HashSet;
use std::path::Path;

pub use noqa::Noqa;
pub use registry::{all_rules, find_rule};
pub use rule::{Check, FileType, Rule, Severity, Span, StateIssue};
pub use salz_salt::{RenderEnv, RenderError, SaltVersion};
pub use source::Source;
pub use version::{LintOptions, VersionContext};

/// One problem found in a file.
#[derive(Debug, Clone)]
pub struct Finding {
    pub rule: &'static Rule,
    /// 1-based line number.
    pub line: usize,
    /// The text of that line.
    pub source_line: String,
    /// Extra explanation (version rules); printed after the short description.
    pub detail: Option<String>,
}

/// Lint `text` (the content of `path`) with the `enabled` rules; the version
/// rules do not run.
pub fn lint(path: &Path, text: &str, enabled: &[&'static Rule]) -> Vec<Finding> {
    lint_with(path, text, enabled, &LintOptions::default()).0
}

/// Like [`lint`], with options. Rules that do not apply to the file's type
/// are skipped; findings are sorted by line, then rule ID. Also returns why
/// the file could not be rendered for the version rules, if it could not
/// (never a finding). Top files get no version checks.
pub fn lint_with(
    path: &Path,
    text: &str,
    enabled: &[&'static Rule],
    opts: &LintOptions,
) -> (Vec<Finding>, Option<RenderError>) {
    let file_type = FileType::from_path(path);
    let source = Source::new(text);
    let lines = source.lines();
    let mut findings = Vec::new();
    let mut push = |rule: &'static Rule, line: usize, detail: Option<String>| {
        let source_line = lines.get(line - 1).cloned().unwrap_or_default();
        findings.push(Finding {
            rule,
            line,
            source_line,
            detail,
        });
    };

    let applicable: Vec<&'static Rule> = enabled
        .iter()
        .copied()
        .filter(|r| r.applies_to(file_type))
        .collect();
    let mut state_rules = Vec::new();
    for &rule in &applicable {
        match rule.check {
            Check::Line(check) => {
                for line in matching_lines(lines, rule.id, check) {
                    push(rule, line, None);
                }
            }
            Check::LineRaw(check) => {
                for line in matching_lines(source.raw_blanked_lines(), rule.id, check) {
                    push(rule, line, None);
                }
            }
            Check::Text(check) => {
                for span in check(&source) {
                    let suppressed = (span.first..=span.last)
                        .filter_map(|n| lines.get(n - 1))
                        .any(|l| noqa::line_suppresses(l, rule.id));
                    if !suppressed {
                        push(rule, span.line, None);
                    }
                }
            }
            Check::Path(check) => {
                if check(path) {
                    push(rule, 1, None);
                }
            }
            Check::States(check) => state_rules.push((rule, check)),
        }
    }

    let mut render_error = None;
    if let (Some(ctx), false, false) = (opts.version, state_rules.is_empty(), is_top_file(path)) {
        match salz_salt::extract_states(path, &lines.join("\n"), &ctx.render) {
            Ok(states) => {
                let mut seen = HashSet::new();
                for state in &states {
                    for &(rule, check) in &state_rules {
                        let Some(issue) = check(state, ctx) else {
                            continue;
                        };
                        let line = locate::locate_state(lines, state, issue.at_function);
                        let suppressed = lines
                            .get(line - 1)
                            .is_some_and(|l| noqa::line_suppresses(l, rule.id));
                        if !suppressed && seen.insert((line, rule.id)) {
                            push(rule, line, Some(issue.detail));
                        }
                    }
                }
            }
            Err(err) => render_error = Some(err),
        }
    }
    findings.sort_by(|a, b| (a.line, a.rule.id).cmp(&(b.line, b.rule.id)));
    (findings, render_error)
}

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

/// A Salt top file, by name: `top.sls` (Salt's default `state_top`), or a
/// name ending in `_top.sls` / `-top.sls` (`state_top.sls`, copied or linked
/// to `top.sls`). Top files map targets to SLS names; read as states they
/// would look like short-form declarations.
fn is_top_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name == "top.sls" || name.ends_with("_top.sls") || name.ends_with("-top.sls")
}

#[cfg(test)]
mod tests {
    #[test]
    fn top_files_by_name() {
        for name in [
            "top.sls",
            "salt/top.sls",
            "dev/state_top.sls",
            "pillar-top.sls",
        ] {
            assert!(is_top_file(Path::new(name)), "{name}");
        }
        for name in [
            "laptop.sls",
            "desktop/init.sls",
            "top.yaml",
            "-",
            "stop.sls",
        ] {
            assert!(!is_top_file(Path::new(name)), "{name}");
        }
    }

    use super::*;

    fn rule(id: &str) -> &'static Rule {
        find_rule(id).unwrap()
    }

    fn lines_of(findings: &[Finding]) -> Vec<(usize, &str)> {
        findings.iter().map(|f| (f.line, f.rule.id)).collect()
    }

    fn version_ctx(version: SaltVersion) -> VersionContext {
        VersionContext::new(
            version,
            Vec::new(),
            Default::default(),
            RenderEnv::new(".".into(), version),
        )
    }

    fn lint_3008(path: &str, text: &str, ids: &[&str]) -> (Vec<Finding>, Option<RenderError>) {
        let ctx = version_ctx(SaltVersion::V3008);
        let rules: Vec<_> = ids.iter().map(|id| rule(id)).collect();
        let opts = LintOptions {
            version: Some(&ctx),
        };
        lint_with(Path::new(path), text, &rules, &opts)
    }

    const DOCKER: &str = "web:\n  docker_container.running: []\n";

    #[test]
    fn states_rules_skipped_without_version() {
        assert!(lint(Path::new("a.sls"), DOCKER, &[rule("301")]).is_empty());
    }

    #[test]
    fn version_rule_reports_with_detail() {
        let (found, err) = lint_3008("a.sls", DOCKER, &["301"]);
        assert!(err.is_none());
        assert_eq!(lines_of(&found), [(2, "301")]);
        assert!(
            found[0]
                .detail
                .as_deref()
                .unwrap()
                .starts_with("docker_container is not part of Salt 3008")
        );
        assert_eq!(found[0].source_line, "  docker_container.running: []");
    }

    #[test]
    fn render_error_returned_not_reported() {
        let text = "{% if %}\nweb: \n  docker_container.running: []\n";
        let (found, err) = lint_3008("a.sls", text, &["201", "301"]);
        assert_eq!(lines_of(&found), [(2, "201")]);
        assert!(matches!(err, Some(RenderError::Jinja(_))));
    }

    #[test]
    fn render_skipped_when_no_state_rule_applies() {
        let (found, err) = lint_3008("a.sls", "{% if %}\n", &["201"]);
        assert!(found.is_empty());
        assert!(err.is_none());
        let (_, err) = lint_3008("a.jinja", "{% if %}\n", &["301"]);
        assert!(err.is_none());
    }

    #[test]
    fn noqa_on_located_line() {
        let text =
            "web:\n  docker_container.running: []  # noqa: 301\nb:\n  docker_image.present: []\n";
        let (found, _) = lint_3008("a.sls", text, &["301"]);
        assert_eq!(lines_of(&found), [(4, "301")]);
    }

    #[test]
    fn duplicate_loop_states_one_finding() {
        let text =
            "{% for n in ['a', 'b'] %}\n{{ n }}:\n  docker_container.running: []\n{% endfor %}\n";
        let (found, _) = lint_3008("a.sls", text, &["301"]);
        assert_eq!(lines_of(&found), [(3, "301")]);
    }

    #[test]
    fn crlf_source_renders() {
        let (found, err) = lint_3008(
            "a.sls",
            "web:\r\n  docker_container.running: []\r\n",
            &["301"],
        );
        assert!(err.is_none());
        assert_eq!(lines_of(&found), [(2, "301")]);
    }

    #[test]
    fn both_version_rules_on_one_file() {
        let text = "a:\n  file.manged: []\nb:\n  boto_vpc.present: []\n";
        let (found, _) = lint_3008("a.sls", text, &["301", "302"]);
        assert_eq!(lines_of(&found), [(2, "302"), (4, "301")]);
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
