//! A file's text, prepared for the rules.

/// The text of one file, with line breaks normalised.
#[derive(Debug)]
pub struct Source {
    lines: Vec<String>,
}

impl Source {
    /// Prepare `text`: `\r\n` and a lone `\r` become `\n` (like Python's
    /// universal newlines, which salt-lint relies on); a BOM is kept.
    pub fn new(text: &str) -> Self {
        let normalised = text.replace("\r\n", "\n").replace('\r', "\n");
        let lines = normalised.split('\n').map(str::to_owned).collect();
        Source { lines }
    }

    /// The lines without their line breaks. A final line break yields a
    /// trailing empty line, like Python's `str.split("\n")`.
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// The lines with Jinja `{% raw %}` blocks blanked out (same line count).
    pub fn raw_blanked_lines(&self) -> &[String] {
        // Raw-block handling arrives with the Jinja rules.
        &self.lines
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
    fn empty_source_has_one_empty_line() {
        assert_eq!(Source::new("").lines(), [""]);
    }
}
