//! End-to-end tests of the `salz` command line.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn salz(dir: &Path, args: &[&str]) -> Output {
    salz_stdin(dir, args, "")
}

fn salz_stdin(dir: &Path, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_salz"))
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn write(dir: &Path, name: &str, content: &[u8]) {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// `(file, line, id)` from JSON output.
fn findings(o: &Output) -> Vec<(String, u64, String)> {
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).expect("JSON output");
    v.as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["filename"].as_str().unwrap().to_owned(),
                f["linenumber"].as_u64().unwrap(),
                f["id"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn files_of(o: &Output) -> Vec<String> {
    let mut f: Vec<_> = findings(o).into_iter().map(|(f, _, _)| f).collect();
    f.dedup();
    f
}

const BAD: &[u8] = b"a: 1 \n";

#[test]
fn default_path_is_current_directory_recursive() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.sls", BAD);
    write(dir.path(), "sub/b.sls", BAD);
    write(dir.path(), "sub/c.txt", BAD);
    write(dir.path(), ".hidden/d.sls", BAD);
    write(dir.path(), "ignored/e.sls", BAD);
    write(dir.path(), ".gitignore", b"ignored/\n");
    let o = salz(
        dir.path(),
        &["check", "--isolated", "--output-format", "json"],
    );
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(files_of(&o), ["a.sls", "sub/b.sls"]);
}

#[test]
fn directory_walk_collects_jinja_templates() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["s/x.jinja", "s/y.jinja2", "s/z.j2", "s/w.sls", "s/v.yml"] {
        write(dir.path(), name, BAD);
    }
    let o = salz(
        dir.path(),
        &["check", "--isolated", "--output-format", "json", "s"],
    );
    assert_eq!(
        files_of(&o),
        ["s/w.sls", "s/x.jinja", "s/y.jinja2", "s/z.j2"]
    );
}

#[test]
fn explicit_file_of_any_type_is_linted() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "v.yml", BAD);
    let o = salz(
        dir.path(),
        &["check", "--isolated", "--output-format", "json", "v.yml"],
    );
    assert_eq!(
        findings(&o),
        [
            ("v.yml".into(), 1, "201".into()),
            ("v.yml".into(), 1, "205".into())
        ]
    );
}

#[test]
fn glob_argument_is_expanded() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "states/a/one.sls", BAD);
    write(dir.path(), "states/two.sls", BAD);
    write(dir.path(), "states/three.jinja", BAD);
    let o = salz(
        dir.path(),
        &[
            "check",
            "--isolated",
            "--output-format",
            "json",
            "states/**/*.sls",
        ],
    );
    assert_eq!(files_of(&o), ["states/a/one.sls", "states/two.sls"]);
    let o = salz(
        dir.path(),
        &[
            "check",
            "--isolated",
            "--output-format",
            "json",
            "states/*.sls",
        ],
    );
    assert_eq!(files_of(&o), ["states/two.sls"]);
}

#[test]
fn glob_with_leading_dot_slash_is_expanded() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "states/a/one.sls", BAD);
    write(dir.path(), "states/two.sls", BAD);
    let o = salz(
        dir.path(),
        &[
            "check",
            "--isolated",
            "--output-format",
            "json",
            "./states/**/*.sls",
        ],
    );
    assert_eq!(files_of(&o), ["states/a/one.sls", "states/two.sls"]);
}

#[test]
fn missing_path_and_empty_glob_are_errors() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.sls", BAD);
    for arg in ["nope.sls", "nothing/*.sls"] {
        let o = salz(
            dir.path(),
            &[
                "check",
                "--isolated",
                "--output-format",
                "json",
                "a.sls",
                arg,
            ],
        );
        assert_eq!(o.status.code(), Some(2), "{arg}");
        assert!(stderr(&o).contains(arg), "{arg}: {}", stderr(&o));
        assert_eq!(files_of(&o), ["a.sls"], "other files are still linted");
    }
}

#[test]
fn dash_reads_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let o = salz_stdin(
        dir.path(),
        &["check", "--isolated", "--output-format", "json", "-"],
        "a: {{x}} \n",
    );
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        findings(&o),
        [("-".into(), 1, "201".into()), ("-".into(), 1, "206".into())]
    );
}

#[test]
fn stdin_filename_sets_name_and_type() {
    let dir = tempfile::tempdir().unwrap();
    let args = [
        "check",
        "--isolated",
        "--output-format",
        "json",
        "--stdin-filename",
        "states/a.b.sls",
        "-",
    ];
    let o = salz_stdin(dir.path(), &args, "a: 1\n");
    assert_eq!(findings(&o), [("states/a.b.sls".into(), 1, "214".into())]);
    let o = salz_stdin(
        dir.path(),
        &[
            "check",
            "--isolated",
            "--output-format",
            "json",
            "--stdin-filename",
            "t.jinja",
        ],
        "\tx\n",
    );
    assert_eq!(
        findings(&o),
        [],
        "203 is SLS-only; --stdin-filename alone reads stdin"
    );
}

#[test]
fn stdin_is_not_read_implicitly() {
    let dir = tempfile::tempdir().unwrap();
    let o = salz_stdin(
        dir.path(),
        &["check", "--isolated", "--output-format", "json"],
        "a: 1 \n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(findings(&o), []);
}

#[test]
fn unreadable_file_reports_error_and_continues() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "good.sls", BAD);
    write(dir.path(), "binary.sls", b"a: \xff\xfe\n");
    let o = salz(
        dir.path(),
        &[
            "check",
            "--isolated",
            "--output-format",
            "json",
            "good.sls",
            "binary.sls",
        ],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("binary.sls"), "{}", stderr(&o));
    assert_eq!(files_of(&o), ["good.sls"]);
}

#[test]
fn exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "clean.sls", b"a: 1\n");
    write(dir.path(), "bad.sls", BAD);
    assert_eq!(
        salz(dir.path(), &["check", "--isolated", "clean.sls"])
            .status
            .code(),
        Some(0)
    );
    assert_eq!(
        salz(dir.path(), &["check", "--isolated", "bad.sls"])
            .status
            .code(),
        Some(1)
    );
    let o = salz(
        dir.path(),
        &["check", "--isolated", "--select", "nope", "clean.sls"],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("nope"));
    write(dir.path(), "salz.toml", b"selec = []\n");
    assert_eq!(
        salz(dir.path(), &["check", "clean.sls"]).status.code(),
        Some(2)
    );
}

#[test]
fn text_output_and_summary() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "bad.sls", BAD);
    let o = salz(dir.path(), &["check", "--isolated", "bad.sls"]);
    assert_eq!(
        stdout(&o),
        "bad.sls:1: 201 [INFO] Trailing whitespace\nFound 1 problem.\n"
    );
    let o = salz(dir.path(), &["check", "--isolated", "-q", "bad.sls"]);
    assert_eq!(stdout(&o), "bad.sls:1: 201 [INFO] Trailing whitespace\n");
}

#[test]
fn verbose_lists_checked_files_on_stderr() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.sls", b"a: 1\n");
    let o = salz(dir.path(), &["check", "--isolated", "-v", "a.sls"]);
    assert!(stderr(&o).contains("a.sls"), "{}", stderr(&o));
    assert_eq!(stdout(&o), "");
}

#[test]
fn config_verbosity_counts_like_v() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.sls", b"a: 1\n");
    write(dir.path(), ".salt-lint", b"verbosity: 1\n");
    let o = salz(dir.path(), &["check", "a.sls"]);
    assert!(stderr(&o).contains("a.sls"), "{}", stderr(&o));
}

#[test]
fn rule_shows_documentation() {
    let dir = tempfile::tempdir().unwrap();
    let o = salz(dir.path(), &["rule", "206"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        stdout(&o),
        "206: Jinja variables should have spaces before and after: '{{ var_name }}'\n\n\
         Jinja variables should have spaces before and after: '{{ var_name }}'\n\n\
         Tags:     formatting, jinja\n\
         Severity: LOW\n\
         Files:    sls, jinja\n"
    );
    let o = salz(dir.path(), &["rule", "204"]);
    assert!(stdout(&o).contains("Files:    all\n"), "{}", stdout(&o));
}

#[test]
fn rule_all_lists_every_rule() {
    let dir = tempfile::tempdir().unwrap();
    let o = salz(dir.path(), &["rule", "--all"]);
    assert_eq!(o.status.code(), Some(0));
    let headers = stdout(&o)
        .lines()
        .filter(|l| l.len() > 4 && l.as_bytes()[3] == b':')
        .count();
    assert_eq!(headers, 34);
}

#[test]
fn rule_unknown_or_missing_is_error() {
    let dir = tempfile::tempdir().unwrap();
    let o = salz(dir.path(), &["rule", "999"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("999"));
    assert_eq!(salz(dir.path(), &["rule"]).status.code(), Some(2));
}

#[test]
fn tag_lists_tags_with_rules() {
    let dir = tempfile::tempdir().unwrap();
    let o = salz(dir.path(), &["tag"]);
    assert_eq!(o.status.code(), Some(0));
    let out = stdout(&o);
    let lines: Vec<_> = out.lines().collect();
    assert_eq!(lines.len(), 4, "{out}");
    assert!(
        lines[0].starts_with("deprecation") && lines[0].contains("901, 902"),
        "{out}"
    );
    assert!(
        lines[1].starts_with("formatting") && lines[1].contains("201, 202"),
        "{out}"
    );
    assert_eq!(lines[2], "jinja        202, 206, 209, 211");
    assert_eq!(lines[3], "version      301, 302");
}

#[test]
fn salt_lint_config_with_unknown_rule_names_warns() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.sls", b"a: 1\n");
    write(
        dir.path(),
        ".salt-lint",
        b"skip_list:\n  - 218\nrules:\n  801:\n    ignore: x/*\n",
    );
    let o = salz(dir.path(), &["check", "a.sls"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("218") && stderr(&o).contains("801"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn salt_lint_tags_with_only_unknown_names_select_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.sls", BAD);
    write(dir.path(), ".salt-lint", b"tags:\n  - nonexistent\n");
    let o = salz(dir.path(), &["check", "a.sls"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "salt-lint runs no rule here: {}",
        stderr(&o)
    );
}

#[test]
fn salz_toml_with_unknown_rule_name_is_error() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.sls", b"a: 1\n");
    write(dir.path(), "salz.toml", b"ignore = [\"218\"]\n");
    assert_eq!(salz(dir.path(), &["check", "a.sls"]).status.code(), Some(2));
}

const DOCKER: &[u8] = b"web:\n  docker_container.running: []\n";

#[test]
fn detail_in_text_and_json() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "web.sls", DOCKER);
    let o = salz(
        dir.path(),
        &["check", "--isolated", "--salt-version", "3008", "web.sls"],
    );
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        stdout(&o).lines().next().unwrap(),
        r#"web.sls:2: 301 [HIGH] State module not available in this Salt version: docker_container is not part of Salt 3008; it is provided by saltext-dockermod (add it to "extensions" once installed)"#
    );
    let o = salz(
        dir.path(),
        &[
            "check",
            "--isolated",
            "--salt-version",
            "3008",
            "--output-format",
            "json",
            "web.sls",
        ],
    );
    let json: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(
        json[0]["message"],
        r#"State module not available in this Salt version: docker_container is not part of Salt 3008; it is provided by saltext-dockermod (add it to "extensions" once installed)"#
    );
    // Without a version, nothing to report and no detail anywhere.
    let o = salz(dir.path(), &["check", "--isolated", "web.sls"]);
    assert_eq!(o.status.code(), Some(0));
}

#[test]
fn render_error_only_with_verbose() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "bad.sls",
        b"{% if %}\nweb:\n  docker_container.running: []\n",
    );
    let args = ["check", "--isolated", "--salt-version", "3008", "bad.sls"];
    let o = salz(dir.path(), &args);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(!stderr(&o).contains("not rendered"), "{}", stderr(&o));
    let mut verbose = args.to_vec();
    verbose.push("-v");
    let o = salz(dir.path(), &verbose);
    assert_eq!(o.status.code(), Some(0));
    assert!(
        stderr(&o).contains("bad.sls: not rendered: jinja: "),
        "{}",
        stderr(&o)
    );
}

#[test]
fn salt_version_flag_rejects_3007() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "web.sls", DOCKER);
    let o = salz(
        dir.path(),
        &["check", "--isolated", "--salt-version", "3007", "web.sls"],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(
        stderr(&o).contains(r#"unsupported Salt version "3007" (supported: 3006, 3008)"#),
        "{}",
        stderr(&o)
    );
}

#[test]
fn salt_version_from_salz_toml_with_extension() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "web.sls", DOCKER);
    write(dir.path(), "salz.toml", b"salt_version = 3008\n");
    assert_eq!(
        salz(dir.path(), &["check", "web.sls"]).status.code(),
        Some(1)
    );
    write(
        dir.path(),
        "salz.toml",
        b"salt_version = 3008\nextensions = [\"saltext.dockermod\"]\n",
    );
    assert_eq!(
        salz(dir.path(), &["check", "web.sls"]).status.code(),
        Some(0)
    );
}

#[test]
fn stdin_is_checked_against_salt_version() {
    let dir = tempfile::tempdir().unwrap();
    let o = salz_stdin(
        dir.path(),
        &["check", "--isolated", "--salt-version", "3008", "-"],
        "web:\n  docker_container.running: []\n",
    );
    assert_eq!(o.status.code(), Some(1));
    assert!(stdout(&o).starts_with("-:2: 301 "), "{}", stdout(&o));
}

#[test]
fn stdin_filename_named_from_file_root() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "salz.toml",
        b"salt_version = \"3008\"\nfile_roots = [\"salt\"]\nselect = [\"version\"]\n",
    );
    write(
        dir.path(),
        "salt/nginx/map.jinja",
        b"{% set container = \"docker_container.running\" %}",
    );
    let init = "{% from \"nginx/map.jinja\" import container %}\nweb:\n  {{ container }}:\n    - image: nginx\n";
    let o = salz_stdin(
        dir.path(),
        &["check", "--stdin-filename", "salt/nginx/init.sls", "-"],
        init,
    );
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(stdout(&o).contains("301"), "{}", stdout(&o));
}

#[test]
fn dot_dot_path_from_subdirectory_resolves_relative_import() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "salz.toml",
        b"salt_version = \"3008\"\nfile_roots = [\"salt\"]\nselect = [\"version\"]\n",
    );
    write(
        dir.path(),
        "salt/nginx/map.jinja",
        b"{% set container = \"docker_container.running\" %}",
    );
    write(
        dir.path(),
        "salt/nginx/init.sls",
        b"{% from \"./map.jinja\" import container %}\nweb:\n  {{ container }}:\n    - image: nginx\n",
    );
    write(dir.path(), "docs/README", b"");
    let o = salz(
        &dir.path().join("docs"),
        &["check", "../salt/nginx/init.sls"],
    );
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(stdout(&o).contains("301"), "{}", stdout(&o));
}
