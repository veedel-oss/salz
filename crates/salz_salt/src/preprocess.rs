//! Shebang handling and rewriting of Salt's own Jinja tags for minijinja.

use std::sync::LazyLock;

use regex::{Captures, Regex};

/// How an SLS file is rendered, from its `#!` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Renderer {
    /// No shebang, or one made only of `jinja` and `yaml`.
    JinjaYaml,
    /// `#!yaml`: parse without Jinja.
    Yaml,
    /// Any other renderer; carries the shebang line.
    Unsupported(String),
}

/// The renderer named by the first line, Salt's default (`jinja|yaml`) when
/// the file has no shebang.
pub fn renderer_for(source: &str) -> Renderer {
    let first = source.split('\n').next().unwrap_or("").trim_end();
    let Some(pipe) = first.strip_prefix("#!") else {
        return Renderer::JinjaYaml;
    };
    let parts: Vec<String> = pipe
        .split('|')
        .map(|p| p.trim().to_ascii_lowercase())
        .collect();
    let jinja = parts.iter().any(|p| p == "jinja");
    let yaml = parts.iter().any(|p| p == "yaml");
    let only_known = parts.iter().all(|p| p == "jinja" || p == "yaml");
    match (only_known, jinja, yaml) {
        (true, true, _) => Renderer::JinjaYaml,
        (true, false, true) => Renderer::Yaml,
        _ => Renderer::Unsupported(first.to_owned()),
    }
}

static RAW_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)\{%[+-]?\s?raw\s?[+-]?%\}.*?\{%[+-]?\s?endraw\s?[+-]?%\}").unwrap()
});

static SALT_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?s)\{%([+-]?)\s*(import_yaml|import_json|import_text|load_yaml|load_json|load_text|endload|profile|endprofile)\b(.*?)([+-]?)%\}",
    )
    .unwrap()
});

static IMPORT_BODY: LazyLock<Regex> = LazyLock::new(|| {
    // `with context` / `without context` are accepted by Salt; an include
    // always sees the context.
    Regex::new(r"(?s)^\s*(.+?)\s+as\s+(\w+)(?:\s+with(?:out)?\s+context)?\s*$").unwrap()
});

static LOAD_BODY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)^\s*as\s+(\w+)\s*$").unwrap());

/// Rewrite Salt's Jinja extension tags (`import_yaml`, `load_yaml`,
/// `profile`, …) into plain Jinja that minijinja understands. Text inside
/// `{% raw %}` blocks is left alone. The result always has the same number of
/// lines as the input, so line numbers in render errors stay meaningful.
pub fn rewrite_salt_tags(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut open_loads: Vec<(String, String)> = Vec::new(); // (variable, kind)
    let mut last = 0;
    for raw in RAW_BLOCK.find_iter(source) {
        out.push_str(&rewrite_segment(
            &source[last..raw.start()],
            &mut open_loads,
        ));
        out.push_str(raw.as_str());
        last = raw.end();
    }
    out.push_str(&rewrite_segment(&source[last..], &mut open_loads));
    out
}

fn rewrite_segment(text: &str, open_loads: &mut Vec<(String, String)>) -> String {
    SALT_TAG
        .replace_all(text, |c: &Captures| {
            let original = &c[0];
            let replacement = rewrite_tag(c, open_loads).unwrap_or_else(|| original.to_owned());
            keep_newlines(original, replacement)
        })
        .into_owned()
}

fn rewrite_tag(c: &Captures, open_loads: &mut Vec<(String, String)>) -> Option<String> {
    let (left, tag, body, right) = (&c[1], &c[2], &c[3], &c[4]);
    let tag_text = |inner: &str| format!("{{%{left} {inner} {right}%}}");
    match tag {
        "import_yaml" | "import_json" | "import_text" => {
            // Included in the same render, so imports share its fuel and
            // nesting limit: a recursive import is a render error.
            let m = IMPORT_BODY.captures(body)?;
            let (name, var) = (&m[1], &m[2]);
            let kind = &tag["import_".len()..];
            let mut s = format!("{{%{left} set {var} %}}{{% include {name} %}}");
            if kind == "text" {
                s.push_str(&format!("{{% endset {right}%}}"));
            } else {
                s.push_str(&format!(
                    r#"{{% endset %}}{{% set {var} = {var} | salz_parse("{kind}") {right}%}}"#
                ));
            }
            Some(s)
        }
        "load_yaml" | "load_json" | "load_text" => {
            let m = LOAD_BODY.captures(body)?;
            let kind = &tag["load_".len()..];
            open_loads.push((m[1].to_owned(), kind.to_owned()));
            Some(tag_text(&format!("set {}", &m[1])))
        }
        "endload" => {
            let (var, kind) = open_loads.pop()?;
            let mut s = tag_text("endset");
            if kind != "text" {
                s.push_str(&format!("{{% set {var} = {var} | load_{kind} %}}"));
            }
            Some(s)
        }
        "profile" => Some(tag_text("if true")),
        "endprofile" => Some(tag_text("endif")),
        _ => None,
    }
}

/// Put the newlines of `original` into `replacement` (before its last `%}`),
/// so the rewrite never changes the line count.
fn keep_newlines(original: &str, mut replacement: String) -> String {
    let missing = original.matches('\n').count();
    if missing > 0 {
        let at = replacement.rfind("%}").unwrap_or(replacement.len());
        let at = if replacement[..at].ends_with(['-', '+']) {
            at - 1
        } else {
            at
        };
        replacement.insert_str(at, &"\n".repeat(missing));
    }
    replacement
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_shebang_is_jinja_yaml() {
        assert_eq!(renderer_for("a:\n  pkg.installed\n"), Renderer::JinjaYaml);
        assert_eq!(renderer_for(""), Renderer::JinjaYaml);
        assert_eq!(renderer_for("#!jinja|yaml\na: b\n"), Renderer::JinjaYaml);
        assert_eq!(renderer_for("#!yaml | jinja\n"), Renderer::JinjaYaml);
        assert_eq!(renderer_for("#!jinja\n"), Renderer::JinjaYaml);
        assert_eq!(renderer_for("# comment\n#!py\n"), Renderer::JinjaYaml);
    }

    #[test]
    fn py_shebang_unsupported() {
        assert_eq!(
            renderer_for("#!py\ndef run(): pass\n"),
            Renderer::Unsupported("#!py".into())
        );
        assert_eq!(
            renderer_for("#!jinja|yaml|gpg\n"),
            Renderer::Unsupported("#!jinja|yaml|gpg".into())
        );
        assert_eq!(
            renderer_for("#!pyobjects\n"),
            Renderer::Unsupported("#!pyobjects".into())
        );
    }

    #[test]
    fn yaml_shebang_is_yaml() {
        assert_eq!(renderer_for("#!yaml\na: b\n"), Renderer::Yaml);
        assert_eq!(renderer_for("#!YAML\r\n"), Renderer::Yaml);
    }

    #[test]
    fn import_becomes_include_in_set_block() {
        assert_eq!(
            rewrite_salt_tags(r#"{% import_yaml "defaults.yaml" as d %}"#),
            r#"{% set d %}{% include "defaults.yaml" %}{% endset %}{% set d = d | salz_parse("yaml") %}"#
        );
        assert_eq!(
            rewrite_salt_tags("{% import_json tpldir ~ '/x.json' as cfg %}"),
            r#"{% set cfg %}{% include tpldir ~ '/x.json' %}{% endset %}{% set cfg = cfg | salz_parse("json") %}"#
        );
        assert_eq!(
            rewrite_salt_tags("{%import_text 'motd.txt' as motd%}"),
            r#"{% set motd %}{% include 'motd.txt' %}{% endset %}"#
        );
    }

    #[test]
    fn import_with_or_without_context() {
        for suffix in ["with context", "without  context"] {
            assert_eq!(
                rewrite_salt_tags(&format!("{{% import_text 'm.txt' as m {suffix} %}}")),
                "{% set m %}{% include 'm.txt' %}{% endset %}"
            );
        }
    }

    #[test]
    fn load_block_becomes_set_block() {
        let src = "{% load_yaml as x %}\na: 1\n{% endload %}\n{% load_json as y %}{}{% endload %}";
        assert_eq!(
            rewrite_salt_tags(src),
            "{% set x %}\na: 1\n{% endset %}{% set x = x | load_yaml %}\n\
             {% set y %}{}{% endset %}{% set y = y | load_json %}"
        );
        assert_eq!(
            rewrite_salt_tags("{% load_text as t %}hi{% endload %}"),
            "{% set t %}hi{% endset %}"
        );
    }

    #[test]
    fn profile_tags_removed() {
        assert_eq!(
            rewrite_salt_tags("{% profile as 'slow' %}x{% endprofile %}"),
            "{% if true %}x{% endif %}"
        );
    }

    #[test]
    fn whitespace_control_kept() {
        assert_eq!(
            rewrite_salt_tags(r#"{%- import_yaml "d.yaml" as d -%}"#),
            r#"{%- set d %}{% include "d.yaml" %}{% endset %}{% set d = d | salz_parse("yaml") -%}"#
        );
        assert_eq!(
            rewrite_salt_tags("{%- load_yaml as x +%}a{%+ endload -%}"),
            "{%- set x +%}a{%+ endset -%}{% set x = x | load_yaml %}"
        );
    }

    #[test]
    fn tags_inside_raw_untouched() {
        let src = "{% raw %}{% import_yaml 'a' as b %}{% endraw %}{% import_yaml 'c' as d %}";
        assert_eq!(
            rewrite_salt_tags(src),
            r#"{% raw %}{% import_yaml 'a' as b %}{% endraw %}{% set d %}{% include 'c' %}{% endset %}{% set d = d | salz_parse("yaml") %}"#
        );
    }

    #[test]
    fn unrelated_text_untouched() {
        let src = "a:\n  file.managed:\n    - source: {{ x }}\n{% set y = 1 %}\n";
        assert_eq!(rewrite_salt_tags(src), src);
    }

    #[test]
    fn line_count_preserved() {
        let inputs = [
            "{% import_yaml \"defaults.yaml\"\n   as d %}\nx",
            "{% load_yaml as x %}\na: 1\nb: 2\n{% endload %}\n",
            "{% profile as 'p' %}\n{% endprofile %}\n",
            "{%- import_yaml 'a' as b -%}\n{% raw %}\n{% endraw %}\n",
            "{% load_yaml as x %}\nunclosed\n",
        ];
        for src in inputs {
            assert_eq!(
                rewrite_salt_tags(src).lines().count(),
                src.lines().count(),
                "{src:?}"
            );
        }
    }
}
