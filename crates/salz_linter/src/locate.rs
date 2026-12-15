//! Where in the source a rendered state is written.

use std::sync::LazyLock;

use regex::{Regex, escape};
use salz_salt::StateRef;

/// A line whose value opens a YAML block scalar: `key: |`, `- >-`, `|2` …
static BLOCK_SCALAR_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:-\s+)*(?:[^\s#][^:#]*:\s+)?[|>][-+0-9]*\s*(?:#.*)?$").unwrap()
});

/// A line holding only a Jinja statement or comment: it renders to nothing,
/// so it neither ends a block scalar nor belongs to it.
static JINJA_ONLY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:\{%.*%\}|\{#.*#\})\s*$").unwrap());

/// The 1-based line a finding about `state` is reported on.
///
/// The search starts at the line declaring the state ID (when it is written
/// literally, else at the top) and looks for `module.function`, then for the
/// short form's `module:` line (and, with `at_function`, its `- function`
/// line). Not found: the state ID line, else line 1.
pub fn locate_state(lines: &[String], state: &StateRef, at_function: bool) -> usize {
    let regex = |pattern: String| Regex::new(&pattern).expect("escaped pattern");
    let inside = in_block_scalar(lines);
    let find = |re: &Regex, from: usize| {
        lines
            .iter()
            .enumerate()
            .skip(from)
            .find(|(i, line)| !inside[*i] && re.is_match(line))
            .map(|(i, _)| i)
    };
    let id = escape(&state.id);
    let id_line = find(&regex(format!(r#"^\s*(?:{id}|'{id}'|"{id}")\s*:"#)), 0);
    let start = id_line.unwrap_or(0);
    let module = escape(&state.module);

    if let Some(function) = &state.function {
        let full = regex(format!(
            r"^\s*-?\s*{module}\.{}\s*(?::|$)",
            escape(function)
        ));
        if let Some(i) = find(&full, start) {
            return i + 1;
        }
    }
    if let Some(i) = find(&regex(format!(r"^\s*{module}\s*:")), start) {
        if let (true, Some(function)) = (at_function, &state.function) {
            let item = regex(format!(r"^\s*-\s*{}\s*$", escape(function)));
            if let Some(j) = find(&item, i + 1) {
                return j + 1;
            }
        }
        return i + 1;
    }
    id_line.map_or(1, |i| i + 1)
}

/// For every line, whether it is text of a YAML block scalar: the lines
/// after one that opens a scalar (`key: |`, `- >-`), while they are blank or
/// indented deeper than that line.
fn in_block_scalar(lines: &[String]) -> Vec<bool> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut inside = vec![false; lines.len()];
    let mut open: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        if let Some(level) = open {
            if line.trim().is_empty() || JINJA_ONLY.is_match(line) || indent(line) > level {
                inside[i] = true;
                continue;
            }
            open = None;
        }
        if BLOCK_SCALAR_START.is_match(line) {
            open = Some(indent(line));
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.split('\n').map(str::to_owned).collect()
    }

    fn state(id: &str, module: &str, function: Option<&str>) -> StateRef {
        StateRef {
            id: id.into(),
            module: module.into(),
            function: function.map(Into::into),
        }
    }

    #[test]
    fn locate_skips_block_scalars() {
        let text = lines(
            "web:\n  file.managed:\n    - contents: |\n        docker_container.running:\n  docker_container.running: []\n",
        );
        let s = state("web", "docker_container", Some("running"));
        assert_eq!(locate_state(&text, &s, false), 5);
    }

    #[test]
    fn block_scalar_edges() {
        let pkg = state("web", "pkg", Some("installed"));
        // `key: >-` with a blank line inside the scalar.
        let folded = lines(
            "web:\n  cmd.run:\n    - name: >-\n        echo pkg.installed:\n\n        pkg.installed:\n  pkg.installed: []\n",
        );
        assert_eq!(locate_state(&folded, &pkg, false), 7);
        // A `- |2` list item.
        let item = lines(
            "web:\n  file.managed:\n    - contents:\n      - |2\n          pkg.installed:\n  pkg.installed: []\n",
        );
        assert_eq!(locate_state(&item, &pkg, false), 6);
        // A scalar running to the end of the file: only the ID line is left.
        let to_end = lines("web:\n  file.managed:\n    - contents: |\n        pkg.installed:");
        assert_eq!(locate_state(&to_end, &pkg, false), 1);
    }

    #[test]
    fn jinja_lines_inside_block_scalar() {
        let s = state("web", "docker_container", Some("running"));
        let text = lines(
            "web:\n  file.managed:\n    - contents: |\n{%- for x in [1] %}\n        docker_container.running:\n{# note #}\n{%- endfor %}\n  docker_container.running: []\n",
        );
        assert_eq!(locate_state(&text, &s, false), 8);
    }

    #[test]
    fn literal_function_line() {
        let src = lines("# c\nweb:\n  docker_container.running:\n    - image: x\n");
        let s = state("web", "docker_container", Some("running"));
        assert_eq!(locate_state(&src, &s, false), 3);
        assert_eq!(locate_state(&src, &s, true), 3);
    }

    #[test]
    fn short_form_module_line() {
        let src = lines("web:\n  pkg:\n    - version: 1\n    - instaled\n");
        let s = state("web", "pkg", Some("instaled"));
        assert_eq!(locate_state(&src, &s, false), 2);
        assert_eq!(locate_state(&src, &s, true), 4);
    }

    #[test]
    fn search_starts_at_id() {
        let src = lines("a:\n  pkg.installed: []\nb:\n  pkg.installed: []\n");
        assert_eq!(
            locate_state(&src, &state("b", "pkg", Some("installed")), false),
            4
        );
        assert_eq!(
            locate_state(&src, &state("a", "pkg", Some("installed")), false),
            2
        );
    }

    #[test]
    fn quoted_id_is_found() {
        let src = lines("x:\n  pkg.installed: []\n'b c':\n  pkg.installed: []\n");
        assert_eq!(
            locate_state(&src, &state("b c", "pkg", Some("installed")), false),
            4
        );
    }

    #[test]
    fn generated_id_searches_whole_file() {
        let src = lines("{% for n in ns %}\n{{ n }}:\n  docker_image.present: []\n{% endfor %}\n");
        let s = state("alpine", "docker_image", Some("present"));
        assert_eq!(locate_state(&src, &s, false), 3);
    }

    #[test]
    fn falls_back_to_id_then_line_1() {
        let src = lines("{% set m = 'docker_container' %}\nweb:\n  {{ m }}.running: []\n");
        assert_eq!(
            locate_state(
                &src,
                &state("web", "docker_container", Some("running")),
                false
            ),
            2
        );
        let src = lines("{{ id }}:\n  {{ m }}.running: []\n");
        assert_eq!(
            locate_state(
                &src,
                &state("web", "docker_container", Some("running")),
                false
            ),
            1
        );
    }

    #[test]
    fn module_prefix_does_not_match() {
        let src = lines("a:\n  docker_container_x.running: []\n  docker_container.running: []\n");
        let s = state("a", "docker_container", Some("running"));
        assert_eq!(locate_state(&src, &s, false), 3);
    }

    #[test]
    fn locate_escapes_state_id() {
        let src = lines(
            "x:\n  test.nop: []\n/etc/foo.conf:\n  file.managed: []\nfoo[bar]:\n  file.managed: []\nC:\\path:\n  file.managed: []\n",
        );
        let at = |id: &str| locate_state(&src, &state(id, "file", Some("managed")), false);
        assert_eq!(at("/etc/foo.conf"), 4);
        assert_eq!(at("foo[bar]"), 6);
        assert_eq!(at("C:\\path"), 8);
    }
}
