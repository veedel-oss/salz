//! Version rules: 301 (module not available), 302 (unknown function).

use std::collections::BTreeSet;

use salz_salt::{SaltVersion, StateRef, extensions, version_data};

use crate::VersionContext;
use crate::rule::{Check, FileType, Rule, Severity, StateIssue};

pub(crate) const MODULE_NOT_AVAILABLE: Rule = Rule {
    id: "301",
    short: "State module not available in this Salt version",
    description: "The state module is not available in the configured Salt version \
                  (`salt_version`). Salt 3008 moved most community modules out of Salt core \
                  into Salt extensions: install the extension and list it under `extensions` \
                  in salz.toml. Modules from the project's `_states` directories count as \
                  available; modules salz does not know at all are not reported.",
    tags: &["version"],
    severity: Severity::High,
    file_types: &[FileType::Sls],
    check: Check::States(module_not_available),
};

pub(crate) const UNKNOWN_FUNCTION: Rule = Rule {
    id: "302",
    short: "Unknown function of a state module",
    description: "The function is not one of the state module's functions in the configured \
                  Salt version: usually a typo, or a function added or removed in another Salt \
                  version. Only modules of Salt core are checked; functions of extension and \
                  custom modules are not.",
    tags: &["version"],
    severity: Severity::High,
    file_types: &[FileType::Sls],
    check: Check::States(unknown_function),
};

fn has_module(version: SaltVersion, module: &str) -> bool {
    version_data(version).functions(module).is_some()
}

fn has_function(version: SaltVersion, module: &str, function: &str) -> bool {
    version_data(version)
        .functions(module)
        .is_some_and(|f| f.contains(function))
}

/// The nearest newer, else the nearest older supported version matching `f`,
/// as a message suffix.
fn other_version(
    current: SaltVersion,
    newer: &str,
    f: impl Fn(SaltVersion) -> bool,
) -> Option<String> {
    if let Some(v) = SaltVersion::ALL.into_iter().find(|v| *v > current && f(*v)) {
        return Some(format!(" ({newer} {v})"));
    }
    SaltVersion::ALL
        .into_iter()
        .rev()
        .find(|v| *v < current && f(*v))
        .map(|v| format!(" (removed after {v})"))
}

fn module_not_available(state: &StateRef, ctx: &VersionContext) -> Option<StateIssue> {
    let (module, version) = (state.module.as_str(), ctx.version);
    if ctx.outside_core(module) || has_module(version, module) {
        return None;
    }
    let detail = if let Some(extension) = extensions().provider_of(module) {
        format!(
            r#"{module} is not part of Salt {version}; it is provided by {extension} (add it to "extensions" once installed)"#
        )
    } else {
        let suffix = other_version(version, "added in", |v| has_module(v, module))?;
        format!("{module} is not part of Salt {version}{suffix}")
    };
    Some(StateIssue {
        detail,
        at_function: false,
    })
}

fn unknown_function(state: &StateRef, ctx: &VersionContext) -> Option<StateIssue> {
    let (module, version) = (state.module.as_str(), ctx.version);
    let function = state.function.as_deref()?;
    if ctx.outside_core(module) {
        return None;
    }
    let functions = version_data(version).functions(module)?;
    if functions.contains(function) {
        return None;
    }
    let mut detail = format!(
        "{module}.{function} is not a function of the {module} state module in Salt {version}"
    );
    if let Some(suffix) = other_version(version, "available in", |v| {
        has_function(v, module, function)
    }) {
        detail.push_str(&suffix);
    } else if let Some(similar) = suggest(function, functions) {
        detail.push_str(&format!("; did you mean {similar}?"));
    }
    Some(StateIssue {
        detail,
        at_function: true,
    })
}

/// The one candidate within edit distance 2 of `name` closer than all others.
fn suggest<'a>(name: &str, candidates: &'a BTreeSet<String>) -> Option<&'a str> {
    let mut scored: Vec<(usize, &str)> = candidates
        .iter()
        .map(|c| (levenshtein(name, c), c.as_str()))
        .filter(|(d, _)| *d <= 2)
        .collect();
    scored.sort();
    match scored.as_slice() {
        [(best, c)] if *best > 0 => Some(*c),
        [(best, c), (second, _), ..] if best < second && *best > 0 => Some(*c),
        _ => None,
    }
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitution = previous + usize::from(ca != *cb);
            previous = row[j + 1];
            row[j + 1] = substitution.min(row[j] + 1).min(previous + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use salz_salt::{RenderEnv, SaltVersion, StateRef};

    use super::*;
    use crate::VersionContext;

    fn ctx(version: SaltVersion, extensions: &[&str], custom: &[&str]) -> VersionContext {
        VersionContext::new(
            version,
            extensions.iter().map(|e| e.to_string()).collect(),
            custom
                .iter()
                .map(|m| m.to_string())
                .collect::<BTreeSet<_>>(),
            RenderEnv::new(".".into(), version),
        )
    }

    fn state(module: &str, function: Option<&str>) -> StateRef {
        StateRef {
            id: "x".into(),
            module: module.into(),
            function: function.map(Into::into),
        }
    }

    fn r301(module: &str, ctx: &VersionContext) -> Option<String> {
        module_not_available(&state(module, Some("present")), ctx).map(|i| i.detail)
    }

    fn r302(module: &str, function: &str, ctx: &VersionContext) -> Option<String> {
        unknown_function(&state(module, Some(function)), ctx).map(|i| i.detail)
    }

    #[test]
    fn moved_module_names_extension() {
        assert_eq!(
            r301("docker_container", &ctx(SaltVersion::V3008, &[], &[])).unwrap(),
            r#"docker_container is not part of Salt 3008; it is provided by saltext-dockermod (add it to "extensions" once installed)"#
        );
        assert_eq!(
            r301("docker_container", &ctx(SaltVersion::V3006, &[], &[])),
            None
        );
    }

    #[test]
    fn removed_module_says_removed_after() {
        assert_eq!(
            r301("boto_vpc", &ctx(SaltVersion::V3008, &[], &[])).unwrap(),
            "boto_vpc is not part of Salt 3008 (removed after 3006)"
        );
    }

    #[test]
    fn newer_module_on_3006_says_added_in() {
        assert_eq!(
            r301("ssh_pki", &ctx(SaltVersion::V3006, &[], &[])).unwrap(),
            "ssh_pki is not part of Salt 3006 (added in 3008)"
        );
    }

    #[test]
    fn declared_extension_silences() {
        let c = ctx(SaltVersion::V3008, &["saltext.dockermod"], &[]);
        assert_eq!(r301("docker_container", &c), None);
        assert_eq!(r302("docker_container", "bogus", &c), None);
    }

    #[test]
    fn custom_module_silences() {
        let c = ctx(SaltVersion::V3008, &[], &["docker_container", "mymod"]);
        assert_eq!(r301("docker_container", &c), None);
        assert_eq!(r301("mymod", &c), None);
    }

    #[test]
    fn unknown_module_is_silent() {
        let c = ctx(SaltVersion::V3008, &[], &[]);
        assert_eq!(r301("totally_custom", &c), None);
        assert_eq!(r302("totally_custom", "x", &c), None);
    }

    #[test]
    fn module_rule_ignores_function() {
        let c = ctx(SaltVersion::V3008, &[], &[]);
        assert_eq!(
            module_not_available(&state("file", None), &c).map(|i| i.detail),
            None
        );
        assert!(module_not_available(&state("boto_vpc", None), &c).is_some());
    }

    #[test]
    fn typo_suggests_function() {
        assert_eq!(
            r302("file", "manged", &ctx(SaltVersion::V3008, &[], &[])).unwrap(),
            "file.manged is not a function of the file state module in Salt 3008; did you mean managed?"
        );
        assert_eq!(
            r302("file", "managed", &ctx(SaltVersion::V3008, &[], &[])),
            None
        );
    }

    #[test]
    fn no_suggestion_when_ambiguous_or_far() {
        assert_eq!(
            r302("file", "zzzzzzzz", &ctx(SaltVersion::V3008, &[], &[])).unwrap(),
            "file.zzzzzzzz is not a function of the file state module in Salt 3008"
        );
        let candidates: BTreeSet<String> = ["held", "help"].map(String::from).into();
        assert_eq!(suggest("hela", &candidates), None);
        assert_eq!(suggest("hel", &["held".to_string()].into()), Some("held"));
    }

    #[test]
    fn function_in_other_version_says_so() {
        assert_eq!(
            r302("saltutil", "sync_tops", &ctx(SaltVersion::V3006, &[], &[])).unwrap(),
            "saltutil.sync_tops is not a function of the saltutil state module in Salt 3006 (available in 3008)"
        );
        assert_eq!(
            r302(
                "grains",
                "make_hashable",
                &ctx(SaltVersion::V3008, &[], &[])
            )
            .unwrap(),
            "grains.make_hashable is not a function of the grains state module in Salt 3008 (removed after 3006)"
        );
    }

    #[test]
    fn custom_or_extension_module_functions_unchecked() {
        let c = ctx(SaltVersion::V3008, &["saltext-apache"], &["file"]);
        assert_eq!(r302("apache", "bogus", &c), None);
        assert_eq!(r302("file", "bogus", &c), None);
        assert!(r302("pkg", "bogus", &c).is_some());
    }

    #[test]
    fn function_rule_skips_short_form_without_function() {
        let c = ctx(SaltVersion::V3008, &[], &[]);
        assert!(unknown_function(&state("file", None), &c).is_none());
    }
}
