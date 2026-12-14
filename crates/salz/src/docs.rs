//! `salz rule` and `salz tag`: documentation from the rule registry.

use std::collections::BTreeMap;
use std::io::{self, Write};

use salz_linter::{FileType, Rule, all_rules};

/// Full documentation of one rule.
pub fn write_rule(out: &mut impl Write, rule: &Rule) -> io::Result<()> {
    let files = if rule.file_types.is_empty() {
        "all".to_owned()
    } else {
        rule.file_types
            .iter()
            .map(|t| match t {
                FileType::Sls => "sls",
                FileType::Jinja => "jinja",
                FileType::Other => "other",
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    writeln!(out, "{}: {}\n", rule.id, rule.short)?;
    writeln!(out, "{}\n", rule.description)?;
    writeln!(out, "Tags:     {}", rule.tags.join(", "))?;
    writeln!(out, "Severity: {}", rule.severity)?;
    writeln!(out, "Files:    {files}")
}

/// Every rule, separated by blank lines.
pub fn write_all_rules(out: &mut impl Write) -> io::Result<()> {
    for (i, rule) in all_rules().iter().enumerate() {
        if i > 0 {
            writeln!(out)?;
        }
        write_rule(out, rule)?;
    }
    Ok(())
}

/// Each tag with the IDs of the rules carrying it.
pub fn write_tags(out: &mut impl Write) -> io::Result<()> {
    let mut tags: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for rule in all_rules() {
        for tag in rule.tags {
            tags.entry(tag).or_default().push(rule.id);
        }
    }
    let width = tags.keys().map(|t| t.len()).max().unwrap_or(0) + 1;
    for (tag, ids) in tags {
        writeln!(out, "{tag:<width$} {}", ids.join(", "))?;
    }
    Ok(())
}
