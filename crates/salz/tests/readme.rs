//! The README's rule table is generated from the rule registry.

use salz_linter::{FileType, all_rules};

const START: &str = "<!-- rules:start -->\n";
const END: &str = "<!-- rules:end -->";

fn rule_table() -> String {
    let mut out =
        String::from("| ID | Description | Tags | Severity | Files |\n|---|---|---|---|---|\n");
    for r in all_rules() {
        let files = if r.file_types.is_empty() {
            "all".to_owned()
        } else {
            r.file_types
                .iter()
                .map(|t| match t {
                    FileType::Sls => "sls",
                    FileType::Jinja => "jinja",
                    FileType::Other => "other",
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        out += &format!(
            "| {} | {} | {} | {} | {} |\n",
            r.id,
            r.short.replace('|', "\\|"),
            r.tags.join(", "),
            r.severity,
            files
        );
    }
    out
}

#[test]
fn readme_rule_table_is_current() {
    let readme =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md")).unwrap();
    let start = readme
        .find(START)
        .expect("README lacks <!-- rules:start -->")
        + START.len();
    let end = readme.find(END).expect("README lacks <!-- rules:end -->");
    let expected = rule_table();
    assert!(
        readme[start..end] == expected,
        "README rule table is out of date; replace it with:\n{expected}"
    );
}

#[test]
fn pre_commit_hook_manifest_is_valid() {
    let manifest = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.pre-commit-hooks.yaml"
    ))
    .unwrap();
    for needle in [
        "- id: salz",
        "entry: salz check",
        "language: system",
        "files: \\.(sls|jinja|jinja2|j2)$",
    ] {
        assert!(manifest.contains(needle), "missing `{needle}`");
    }
}
