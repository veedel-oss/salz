//! `# noqa` comments.

/// What a `# noqa` comment on a line suppresses.
#[derive(Debug, PartialEq, Eq)]
pub enum Noqa {
    /// Bare `# noqa`: every rule.
    All,
    /// `# noqa: 204 206`: the listed rule IDs.
    Rules(Vec<String>),
}

impl Noqa {
    /// Parse the `# noqa` comment on `line`, if any.
    pub fn parse(line: &str) -> Option<Noqa> {
        let (_, rest) = line.split_once("# noqa")?;
        let rest = rest.trim_start();
        let rest = rest.strip_prefix(':').unwrap_or(rest);
        let ids: Vec<String> = rest
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect();
        Some(if ids.is_empty() {
            Noqa::All
        } else {
            Noqa::Rules(ids)
        })
    }

    /// Whether this comment suppresses rule `id`.
    pub fn suppresses(&self, id: &str) -> bool {
        match self {
            Noqa::All => true,
            Noqa::Rules(ids) => ids.iter().any(|i| i == id),
        }
    }
}

/// Whether a `# noqa` comment on `line` suppresses rule `id`.
pub fn line_suppresses(line: &str, id: &str) -> bool {
    Noqa::parse(line).is_some_and(|n| n.suppresses(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_comment() {
        assert_eq!(Noqa::parse("a: 1  # just a comment"), None);
    }

    #[test]
    fn noqa_bare_suppresses_all() {
        let n = Noqa::parse("a: {{x}}  # noqa").unwrap();
        assert_eq!(n, Noqa::All);
        assert!(n.suppresses("206"));
        assert!(n.suppresses("901"));
    }

    #[test]
    fn noqa_ids_space_colon_comma_variants() {
        for line in [
            "x  # noqa: 204 206",
            "x  # noqa 204 206",
            "x  # noqa:204 206",
            "x  # noqa: 204,206",
            "x  # noqa: 204, 206",
        ] {
            let n = Noqa::parse(line).unwrap();
            assert!(n.suppresses("204"), "{line}");
            assert!(n.suppresses("206"), "{line}");
            assert!(!n.suppresses("201"), "{line}");
        }
    }

    #[test]
    fn noqa_does_not_match_partial_id() {
        assert!(!line_suppresses("x  # noqa: 2040", "204"));
        assert!(!line_suppresses("x  # noqa: 20", "204"));
    }
}
