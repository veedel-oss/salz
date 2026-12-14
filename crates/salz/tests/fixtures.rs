//! Runs every case under `tests/fixtures/` against the `salz` binary.
//!
//! Format and semantics: `tests/fixtures/README.md`. Each case directory is
//! one test; cases whose rule is not implemented yet are reported as ignored.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::Value;

/// `_features` cases that already run; the gate goes away once configuration
/// support is complete.
const ENABLED_FEATURES: &[&str] = &[
    "comment_lines",
    "noqa_bare",
    "noqa_no_space_after_colon",
    "noqa_rule_ids",
    "upstream_noqa",
];

type Finding = (String, u64, String);

fn fixtures_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn case_files(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_owned();
                if rel != "expected.json" && rel != ".salt-lint" {
                    out.push(rel);
                }
            }
        }
    }
    let mut files = Vec::new();
    walk(dir, dir, &mut files);
    files.sort();
    files
}

fn findings_from(
    value: &Value,
    file_key: &str,
    line_key: &str,
    rule_key: &str,
) -> BTreeSet<Finding> {
    value
        .as_array()
        .expect("array of findings")
        .iter()
        .map(|f| {
            (
                f[file_key].as_str().unwrap().to_owned(),
                f[line_key].as_u64().unwrap(),
                f[rule_key].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn run_case(dir: &Path, rule: Option<&str>) -> Result<(), Failed> {
    let expected: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("expected.json")).unwrap()).unwrap();
    let want = findings_from(&expected["findings"], "file", "line", "rule");

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_salz"));
    cmd.current_dir(dir)
        .args(["check", "--output-format", "json"]);
    if let Some(rule) = rule {
        cmd.args(["--isolated", "--select", rule]);
    } else if dir.join(".salt-lint").exists() {
        cmd.args(["--config", ".salt-lint"]);
    } else {
        cmd.arg("--isolated");
    }
    cmd.args(case_files(dir));
    let output = cmd.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    let expected_code = if want.is_empty() { 0 } else { 1 };
    if output.status.code() != Some(expected_code) {
        return Err(format!(
            "exit status {:?}, expected {expected_code}\nstderr: {stderr}\nstdout: {stdout}",
            output.status.code()
        )
        .into());
    }
    let actual: Value =
        serde_json::from_str(&stdout).map_err(|e| format!("invalid JSON ({e}): {stdout}"))?;
    let got = findings_from(&actual, "filename", "linenumber", "id");
    if got != want {
        let missing: Vec<_> = want.difference(&got).collect();
        let unexpected: Vec<_> = got.difference(&want).collect();
        return Err(format!("missing: {missing:?}\nunexpected: {unexpected:?}").into());
    }
    Ok(())
}

fn main() {
    let args = Arguments::from_args();
    let root = fixtures_root();
    let implemented: BTreeSet<&str> = salz_linter::all_rules().iter().map(|r| r.id).collect();

    let mut trials = Vec::new();
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let name = dir.file_name().unwrap().to_str().unwrap().to_owned();
        if name == "_features" {
            let mut cases: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .collect();
            cases.sort();
            for case in cases {
                let case_name = case.file_name().unwrap().to_str().unwrap().to_owned();
                let enabled = ENABLED_FEATURES.contains(&case_name.as_str());
                trials.push(
                    Trial::test(format!("_features/{case_name}"), move || {
                        run_case(&case, None)
                    })
                    .with_ignored_flag(!enabled),
                );
            }
        } else {
            let enabled = implemented.contains(name.as_str());
            let rule = name.clone();
            trials.push(
                Trial::test(name, move || run_case(&dir, Some(&rule))).with_ignored_flag(!enabled),
            );
        }
    }
    libtest_mimic::run(&args, trials).exit();
}
