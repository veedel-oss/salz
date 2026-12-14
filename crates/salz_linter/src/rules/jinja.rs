//! Jinja formatting rules; they run on the text with `{% raw %}` blocks blanked.

use std::sync::LazyLock;

use regex::Regex;

use crate::rule::{Check, FileType, Rule, Severity};

const JINJA_FILES: &[FileType] = &[FileType::Sls, FileType::Jinja];
const JINJA_TAGS: &[&str] = &["formatting", "jinja"];

pub(crate) const STATEMENT_SPACES: Rule = Rule {
    id: "202",
    short: "Jinja statement should have spaces before and after: '{% statement %}'",
    description: "Jinja statement should have spaces before and after: '{% statement %}'",
    tags: JINJA_TAGS,
    severity: Severity::Low,
    file_types: JINJA_FILES,
    check: Check::LineRaw(statement_without_spaces),
};

pub(crate) const VARIABLE_SPACES: Rule = Rule {
    id: "206",
    short: "Jinja variables should have spaces before and after: '{{ var_name }}'",
    description: "Jinja variables should have spaces before and after: '{{ var_name }}'",
    tags: JINJA_TAGS,
    severity: Severity::Low,
    file_types: JINJA_FILES,
    check: Check::LineRaw(variable_without_spaces),
};

pub(crate) const COMMENT_SPACES: Rule = Rule {
    id: "209",
    short: "Jinja comment should have spaces before and after: '{# comment #}'",
    description: "Jinja comment should have spaces before and after: '{# comment #}'",
    tags: JINJA_TAGS,
    severity: Severity::Low,
    file_types: JINJA_FILES,
    check: Check::LineRaw(comment_without_spaces),
};

pub(crate) const PILLAR_GRAINS_GET: Rule = Rule {
    id: "211",
    short: "pillar.get or grains.get should be formatted differently",
    description: "pillar.get and grains.get should always be formatted like salt['pillar.get']('item'), grains['item1'] or  pillar.get('item')",
    tags: JINJA_TAGS,
    severity: Severity::High,
    file_types: JINJA_FILES,
    check: Check::LineRaw(pillar_grains_get_brackets),
};

static STATEMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{%[^ \-+]|\{%[\-+][^ ]|[^ \-+]%\}|[^ ][\-+]%\}").unwrap());

/// Digits right inside the braces are allowed, so `"{{0}}"` string literals pass.
static VARIABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{\{[^ {}\-+\d]|\{\{[-+][^ {}]|[^ {}\-+\d]\}\}|[^ {}][-+\d]\}\}").unwrap()
});

static COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{#[^ \-+]|\{#[\-+][^ ]|[^ \-+]#\}|[^ ][\-+]#\}").unwrap());

/// `pillar.get[` / `grains.get[` not preceded by a word character.
static GET_BRACKETS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|\W)(?:pillar|grains)\.get\[").unwrap());

fn statement_without_spaces(line: &str) -> bool {
    STATEMENT.is_match(line)
}

fn variable_without_spaces(line: &str) -> bool {
    VARIABLE.is_match(line)
}

fn comment_without_spaces(line: &str) -> bool {
    COMMENT.is_match(line)
}

fn pillar_grains_get_brackets(line: &str) -> bool {
    (line.contains("{{") || line.contains("{%")) && GET_BRACKETS.is_match(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_202_cases() {
        for bad in [
            "{%-set example='bad'+%}",
            "{% if x%}",
            "{%if x %}",
            "{%- if x-%}",
        ] {
            assert!(statement_without_spaces(bad), "{bad}");
        }
        for good in [
            "{%- set example='good' +%}",
            "{% if x %}",
            "{%- if x -%}",
            "{%+ if y +%}",
            "{%",
            "%}",
            "  set x = 1",
        ] {
            assert!(!statement_without_spaces(good), "{good}");
        }
    }

    #[test]
    fn rule_206_cases() {
        for bad in [
            "{{-variable+}}",
            "{{ variable0}}",
            "{{-variable0+}}",
            "{{variable}}  # line 5",
            "{{ \"{{0}}\"}}",
            "{{\"{{0}}\" }}",
            "a: {{x}}-{{y}}",
        ] {
            assert!(variable_without_spaces(bad), "{bad}");
        }
        for good in [
            "{{- variable +}}",
            "{{ \"{{0}}\" }}",
            "    - name: '{${{ key }}}'",
            "a: {{ {'k': 1} | json }}",
            "{{ var }}",
        ] {
            assert!(!variable_without_spaces(good), "{good}");
        }
    }

    #[test]
    fn rule_209_cases() {
        for bad in ["{#-set example='bad'+#}", "{#bad #}", "{# bad#}"] {
            assert!(comment_without_spaces(bad), "{bad}");
        }
        for good in ["{#- set example='good' +#}", "{# fine #}", "{#- fine -#}"] {
            assert!(!comment_without_spaces(good), "{good}");
        }
    }

    #[test]
    fn rule_211_cases() {
        for bad in [
            "        {{ pillar.get['item'] }} # this line is broken",
            "{{ grains.get['os'] }}",
            "    - contents: {{pillar.get['item']}}",
            "{% set item = pillar.get['item'] %}",
            "{{ salt.pillar.get['x'] }}",
        ] {
            assert!(pillar_grains_get_brackets(bad), "{bad}");
        }
        for good in [
            "{{ salt['pillar.get']('item') }}",
            "{{ pillar.get('item') }}",
            "{{ pillar['item'] }}",
            "{{ grains['saltversion'] }}",
            "{{ mypillar.get['x'] }}",
            "pillar.get['x'] outside jinja",
        ] {
            assert!(!pillar_grains_get_brackets(good), "{good}");
        }
    }
}
