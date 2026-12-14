//! The list of all rules.

use crate::rule::Rule;
use crate::rules;

static RULES: &[Rule] = &[
    rules::whitespace::TRAILING_WHITESPACE,
    rules::jinja::STATEMENT_SPACES,
    rules::whitespace::NO_TABS,
    rules::whitespace::LINE_TOO_LONG,
    rules::paths::SLS_EXTENSION,
    rules::jinja::VARIABLE_SPACES,
    rules::modes::MODE_QUOTATION,
    rules::modes::MODE_LEADING_ZERO,
    rules::jinja::COMMENT_SPACES,
    rules::modes::OCTAL_VALUE,
    rules::jinja::PILLAR_GRAINS_GET,
    rules::whitespace::IRREGULAR_SPACES,
    rules::paths::SLS_FILE_NAME,
    rules::typos::ONCHANGES_TYPO,
    rules::typos::REQUIRE_TYPO,
];

/// All rules, sorted by ID.
pub fn all_rules() -> &'static [Rule] {
    RULES
}

/// The rule with this ID.
pub fn find_rule(id: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_sorted() {
        let ids: Vec<_> = RULES.iter().map(|r| r.id).collect();
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(ids, sorted);
    }
}
