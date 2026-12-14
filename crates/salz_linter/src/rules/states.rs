//! Rules about state functions: cmd.wait, cmd.run quiet, deprecated states,
//! and nested dictionaries in `context`/`defaults`.

use std::sync::LazyLock;

use regex::Regex;

use crate::rule::{Check, FileType, Rule, Severity, Span};
use crate::source::Source;

/// A `<module>.<function>` line directly under a state ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StateFn<'a> {
    /// 1-based line number.
    pub line: usize,
    /// Indentation in characters.
    pub indent: usize,
    /// e.g. `cmd.run`
    pub name: &'a str,
}

/// Find the state functions in `src` (see the Phase 1 design, "Rule notes").
///
/// The first indented line under an unindented `key:` sets the function
/// indentation of that block; every line at exactly that indentation that
/// looks like `<module>.<function>` followed by `:` or the end of the line is
/// a state function. Blank, comment and Jinja-only lines are skipped.
pub(crate) fn state_functions(src: &Source) -> Vec<StateFn<'_>> {
    enum Block {
        Outside,
        AwaitingFirstChild,
        Functions(usize),
    }
    let mut block = Block::Outside;
    let mut found = Vec::new();
    for (i, line) in src.lines().iter().enumerate() {
        if is_insignificant(line) {
            continue;
        }
        let indent = indentation(line);
        if indent == 0 {
            block = if STATE_ID.is_match(line) {
                Block::AwaitingFirstChild
            } else {
                Block::Outside
            };
            continue;
        }
        let function_indent = match block {
            Block::Outside => continue,
            Block::AwaitingFirstChild => {
                block = Block::Functions(indent);
                indent
            }
            Block::Functions(n) => n,
        };
        if indent == function_indent
            && let Some(c) = STATE_FUNCTION.captures(line)
        {
            found.push(StateFn {
                line: i + 1,
                indent,
                name: c.get(1).unwrap().as_str(),
            });
        }
    }
    found
}

/// An unindented mapping key (a state ID), optionally followed by a comment.
static STATE_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^\s#].*:\s*(?:#.*)?$").unwrap());

/// `<module>.<function>` followed by `:` or the end of the line.
static STATE_FUNCTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s+([A-Za-z_]\w*\.[A-Za-z_]\w*)(?::|\s*$)").unwrap());

/// `- quiet` as an argument (not `- quietly`).
static QUIET_ARG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s+- quiet(?:[\s:]|$)").unwrap());

/// `- context:` / `- defaults:` with no inline `{`/`[` value; group 1 is the indentation.
static NESTED_DICT_START: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\s+)-\s+(?:context|defaults):[^{\[]*$").unwrap());

/// A `key:` line (with or without a value) after the indentation.
static DICT_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^-{\[\s][^{\[\s]*:(?:\s.*)?$").unwrap());

fn indentation(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).count()
}

/// Blank, comment, or Jinja-only (`{% … %}`, `{# … #}`) lines.
fn is_insignificant(line: &str) -> bool {
    let t = line.trim();
    t.is_empty()
        || t.starts_with('#')
        || (t.starts_with("{%") && t.ends_with("%}"))
        || (t.starts_with("{#") && t.ends_with("#}"))
}

pub(crate) const CMD_WAIT: Rule = Rule {
    id: "213",
    short: "SaltStack recommends using cmd.run together with onchanges, rather than cmd.wait",
    description: "SaltStack recommends using cmd.run together with onchanges, rather than cmd.wait",
    tags: &["formatting"],
    severity: Severity::Low,
    file_types: &[FileType::Sls],
    check: Check::Text(cmd_wait),
};

pub(crate) const CMD_RUN_QUIET: Rule = Rule {
    id: "901",
    short: "Using the quiet argument with cmd.run is deprecated. Use output_loglevel: quiet",
    description: "Using the quiet argument with cmd.run is deprecated. Use output_loglevel: quiet",
    tags: &["deprecation"],
    severity: Severity::High,
    file_types: &[FileType::Sls],
    check: Check::Text(cmd_run_quiet),
};

pub(crate) const NESTED_DICT: Rule = Rule {
    id: "219",
    short: "Nested dictionaries (in context or defaults) should be over-indented",
    description: "Nested dictionaries (in context or defaults) should be over-indented",
    tags: &["formatting"],
    severity: Severity::High,
    file_types: &[FileType::Sls],
    check: Check::Text(nested_dict),
};

/// A rule for a state function deprecated in favour of another one.
macro_rules! deprecated_state {
    ($name:ident, $id:literal, $state:literal, $since:literal) => {
        pub(crate) const $name: Rule = Rule {
            id: $id,
            short: concat!(
                "State '",
                $state,
                "' is deprecated since SaltStack version '",
                $since,
                "'"
            ),
            description: concat!(
                "State '",
                $state,
                "' is deprecated since SaltStack version '",
                $since,
                "'"
            ),
            tags: &["deprecation"],
            severity: Severity::High,
            file_types: &[FileType::Sls],
            check: Check::Text(|src| uses_state(src, $state)),
        };
    };
}

deprecated_state!(
    ELASTICSEARCH_INDEX_ABSENT,
    "902",
    "elasticsearch_index.absent",
    "2017.7.0"
);
deprecated_state!(VIRT_REVERTED, "903", "virt.reverted", "2016.3.0");
deprecated_state!(VIRT_SAVED, "904", "virt.saved", "2016.3.0");
deprecated_state!(VIRT_UNPOWERED, "905", "virt.unpowered", "2016.3.0");
deprecated_state!(DOCKER_ABSENT, "906", "docker.absent", "2017.7.0");
deprecated_state!(
    DOCKER_IMAGE_ABSENT,
    "907",
    "docker.image_absent",
    "2017.7.0"
);
deprecated_state!(
    DOCKER_IMAGE_PRESENT,
    "908",
    "docker.image_present",
    "2017.7.0"
);
deprecated_state!(DOCKER_MOD_WATCH, "909", "docker.mod_watch", "2017.7.0");
deprecated_state!(
    DOCKER_NETWORK_ABSENT,
    "910",
    "docker.network_absent",
    "2017.7.0"
);
deprecated_state!(
    DOCKER_NETWORK_PRESENT,
    "911",
    "docker.network_present",
    "2017.7.0"
);
deprecated_state!(DOCKER_RUNNING, "912", "docker.running", "2017.7.0");
deprecated_state!(DOCKER_STOPPED, "913", "docker.stopped", "2017.7.0");
deprecated_state!(
    DOCKER_VOLUME_ABSENT,
    "914",
    "docker.volume_absent",
    "2017.7.0"
);
deprecated_state!(
    DOCKER_VOLUME_PRESENT,
    "915",
    "docker.volume_present",
    "2017.7.0"
);

fn uses_state(src: &Source, state: &str) -> Vec<Span> {
    state_functions(src)
        .into_iter()
        .filter(|f| f.name == state)
        .map(|f| Span {
            line: f.line,
            first: f.line,
            last: f.line,
        })
        .collect()
}

fn cmd_wait(src: &Source) -> Vec<Span> {
    uses_state(src, "cmd.wait")
}

/// `- quiet` among the arguments of a `cmd.run` state. The argument block
/// ends at a blank line or at a line indented no deeper than the function.
fn cmd_run_quiet(src: &Source) -> Vec<Span> {
    let lines = src.lines();
    let mut spans = Vec::new();
    for f in state_functions(src)
        .into_iter()
        .filter(|f| f.name == "cmd.run")
    {
        for (i, line) in lines.iter().enumerate().skip(f.line) {
            if line.trim().is_empty() {
                break;
            }
            if is_insignificant(line) {
                continue;
            }
            if indentation(line) <= f.indent {
                break;
            }
            if QUIET_ARG.is_match(line) {
                spans.push(Span {
                    line: i + 1,
                    first: f.line,
                    last: i + 1,
                });
            }
        }
    }
    spans
}

/// The first key under `- context:`/`- defaults:` is indented 0–3 columns
/// deeper than the dash, i.e. not over-indented.
fn nested_dict(src: &Source) -> Vec<Span> {
    let lines = src.lines();
    let mut spans = Vec::new();
    for (i, pair) in lines.windows(2).enumerate() {
        let Some(c) = NESTED_DICT_START.captures(&pair[0]) else {
            continue;
        };
        let dash_indent = c[1].chars().count();
        let next = &pair[1];
        let key_indent = indentation(next);
        let rest = next.trim_start();
        if (dash_indent..=dash_indent + 3).contains(&key_indent) && DICT_KEY.is_match(rest) {
            spans.push(Span {
                line: i + 2,
                first: i + 1,
                last: i + 2,
            });
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<(usize, String)> {
        let src = Source::new(text);
        state_functions(&src)
            .into_iter()
            .map(|f| (f.line, f.name.to_owned()))
            .collect()
    }

    fn lines(spans: Vec<Span>) -> Vec<usize> {
        spans.into_iter().map(|s| s.line).collect()
    }

    #[test]
    fn two_and_four_space_styles() {
        assert_eq!(
            names("a:\n  pkg.installed:\n    - name: x\n"),
            [(2, "pkg.installed".into())]
        );
        assert_eq!(
            names("a:\n    pkg.installed:\n        - name: x\n"),
            [(2, "pkg.installed".into())]
        );
    }

    #[test]
    fn colon_less_short_form() {
        assert_eq!(names("echo hi:\n  cmd.wait\n"), [(2, "cmd.wait".into())]);
    }

    #[test]
    fn several_functions_under_one_id() {
        let text =
            "web:\n  pkg.installed:\n    - name: nginx\n  service.running:\n    - enable: True\n";
        assert_eq!(
            names(text),
            [(2, "pkg.installed".into()), (4, "service.running".into())]
        );
    }

    #[test]
    fn nested_key_is_not_a_state_function() {
        let text = "example:\n  file.managed:\n    - context:\n        docker.running: true\n";
        assert_eq!(names(text), [(2, "file.managed".into())]);
    }

    #[test]
    fn jinja_and_comment_lines_between_id_and_function() {
        let text = "{% for x in y %}\n{{ x }}:\n  # comment\n  {% if z %}\n  pkg.installed: []\n  {% endif %}\n{% endfor %}\n";
        assert_eq!(names(text), [(5, "pkg.installed".into())]);
    }

    #[test]
    fn value_with_dot_is_not_a_state_function() {
        assert_eq!(
            names("a:\n  pkg.installed:\n  - name: docker.running\n"),
            [(2, "pkg.installed".into())]
        );
        assert_eq!(names("a: docker.running\n"), []);
    }

    #[test]
    fn deprecated_state_lines() {
        let src = Source::new(
            "example:\n  docker.absent:\n    - name: x\n\nother:\n  docker.absent\nthird:\n  docker.absent_extra:\n",
        );
        assert_eq!(lines(uses_state(&src, "docker.absent")), [2, 6]);
    }

    #[test]
    fn rule_901_quiet_in_cmd_run_block() {
        let text = "a:\n  cmd.run:\n    - name: x\n{% if q %}\n    - quiet\n{% endif %}\n\nb:\n    cmd.run:\n        - quiet  # c\n\nc:\n  cmd.run:\n    - name: x\n\n    - quiet\nd:\n  cmd.script:\n    - quiet\ne:\n  cmd.run:\n    - quietly\n";
        assert_eq!(lines(cmd_run_quiet(&Source::new(text))), [5, 10]);
    }

    #[test]
    fn rule_901_span_covers_function_line() {
        let spans = cmd_run_quiet(&Source::new("a:\n  cmd.run:\n    - quiet\n"));
        assert_eq!(
            spans,
            [Span {
                line: 3,
                first: 2,
                last: 3
            }]
        );
    }

    #[test]
    fn rule_219_cases() {
        let bad = "f:\n  file.managed:\n    - context:\n      custom_var: \"override\"\n    - defaults:\n        a: 1\n";
        assert_eq!(
            nested_dict(&Source::new(bad)),
            [Span {
                line: 4,
                first: 3,
                last: 4
            }]
        );
        let four = "f:\n    file.managed:\n        - context:\n          custom_var: x\n";
        assert_eq!(lines(nested_dict(&Source::new(four))), [4]);
        let nested_no_value = "f:\n  file.managed:\n    - defaults:\n      nested:\n        a: 1\n";
        assert_eq!(lines(nested_dict(&Source::new(nested_no_value))), [4]);
        for good in [
            "f:\n  file.managed:\n    - context:\n        custom_var: x\n",
            "f:\n  file.managed:\n    - context: { custom_var: x }\n",
            "f:\n  file.managed:\n    - defaults: {\n      a: 1\n      }\n",
            "f:\n    file.managed:\n        - context:\n            custom_var: x\n",
            "f:\n  file.managed:\n    - context:\n\n      a: 1\n",
        ] {
            assert!(nested_dict(&Source::new(good)).is_empty(), "{good}");
        }
    }
}
