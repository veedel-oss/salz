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
    rules::states::CMD_WAIT,
    rules::paths::SLS_FILE_NAME,
    rules::typos::ONCHANGES_TYPO,
    rules::typos::REQUIRE_TYPO,
    rules::states::NESTED_DICT,
    rules::version::MODULE_NOT_AVAILABLE,
    rules::version::UNKNOWN_FUNCTION,
    rules::states::CMD_RUN_QUIET,
    rules::states::ELASTICSEARCH_INDEX_ABSENT,
    rules::states::VIRT_REVERTED,
    rules::states::VIRT_SAVED,
    rules::states::VIRT_UNPOWERED,
    rules::states::DOCKER_ABSENT,
    rules::states::DOCKER_IMAGE_ABSENT,
    rules::states::DOCKER_IMAGE_PRESENT,
    rules::states::DOCKER_MOD_WATCH,
    rules::states::DOCKER_NETWORK_ABSENT,
    rules::states::DOCKER_NETWORK_PRESENT,
    rules::states::DOCKER_RUNNING,
    rules::states::DOCKER_STOPPED,
    rules::states::DOCKER_VOLUME_ABSENT,
    rules::states::DOCKER_VOLUME_PRESENT,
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
