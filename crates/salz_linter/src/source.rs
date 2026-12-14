//! A file's text, prepared for the rules.

use std::sync::LazyLock;

use regex::Regex;

/// One `{% raw %}…{% endraw %}` block (non-greedy: each block on its own).
static RAW_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)\{%[+-]?\s?raw\s?[+-]?%\}.*?\{%[+-]?\s?endraw\s?[+-]?%\}").unwrap()
});

/// The text of one file, with line breaks normalised.
#[derive(Debug)]
pub struct Source {
    lines: Vec<String>,
    raw_blanked: Vec<String>,
}

impl Source {
    /// Prepare `text`: `\r\n` and a lone `\r` become `\n` (like Python's
    /// universal newlines, which salt-lint relies on); a BOM is kept.
    pub fn new(text: &str) -> Self {
        let normalised = text.replace("\r\n", "\n").replace('\r', "\n");
        let lines = normalised.split('\n').map(str::to_owned).collect();
        // Each raw block becomes as many line breaks as it spans, so line
        // numbers stay the same.
        let blanked = RAW_BLOCK.replace_all(&normalised, |c: &regex::Captures<'_>| {
            "\n".repeat(c[0].matches('\n').count())
        });
        let raw_blanked = blanked.split('\n').map(str::to_owned).collect();
        Source { lines, raw_blanked }
    }

    /// The lines without their line breaks. A final line break yields a
    /// trailing empty line, like Python's `str.split("\n")`.
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// The lines with Jinja `{% raw %}` blocks blanked out (same line count).
    pub fn raw_blanked_lines(&self) -> &[String] {
        &self.raw_blanked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_normalises_crlf_and_cr() {
        let src = Source::new("a\r\nb\rc\nd");
        assert_eq!(src.lines(), ["a", "b", "c", "d"]);
    }

    #[test]
    fn source_keeps_bom() {
        let src = Source::new("\u{feff}a: 1\n");
        assert_eq!(src.lines(), ["\u{feff}a: 1", ""]);
    }

    #[test]
    fn raw_blocks_blanked_individually() {
        let src = Source::new(
            "{% raw %}\n{{a}}\n{% endraw %}\n{{bad}}\n{% raw %}\n{{b}}\n{% endraw %}\n",
        );
        assert_eq!(
            src.raw_blanked_lines(),
            ["", "", "", "{{bad}}", "", "", "", ""]
        );
    }

    #[test]
    fn raw_blank_keeps_line_numbers_and_surrounding_text() {
        let src = Source::new("a: 1\nx {%- raw -%}{{y}}\n{{z}}{%+ endraw +%} w\nb: 2");
        assert_eq!(src.raw_blanked_lines(), ["a: 1", "x ", " w", "b: 2"]);
        assert_eq!(src.lines().len(), src.raw_blanked_lines().len());
    }

    #[test]
    fn unterminated_raw_block_is_not_blanked() {
        let src = Source::new("{% raw %}\n{{a}}\n");
        assert_eq!(src.raw_blanked_lines(), src.lines());
    }

    #[test]
    fn empty_source_has_one_empty_line() {
        assert_eq!(Source::new("").lines(), [""]);
    }
}
