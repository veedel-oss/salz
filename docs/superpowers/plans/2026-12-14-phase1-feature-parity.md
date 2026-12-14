# Phase 1 – Feature Parity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `salz check` implements all 32 salt-lint rules, both config formats, noqa, rule selection, text/JSON output and exit codes, and passes every Phase 0 fixture.

**Architecture:** Workspace `salz` (bin) → `salz_workspace` (config, discovery, selection, file collection) → `salz_linter` (pure engine + rule registry). The fixture harness drives the real binary.

**Tech Stack:** Rust 2024, clap 4 (derive), regex 1, serde + toml 1 + serde-saphyr 3, globset, ignore, rayon, anstream/owo-colors (colour), serde_json; dev: libtest-mimic.

**Spec:** `docs/superpowers/specs/2026-12-14-phase1-feature-parity-design.md` (fixture semantics: `tests/fixtures/README.md`; rule logic: `docs/rules.md`)

## Global Constraints

- Exit codes: 0 no findings, 1 findings, 2 error.
- Fixtures are the spec; never edit a fixture to make code pass (a wrong fixture is fixed in its own commit, with the reason).
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` are green after every commit.
- No implicit stdin; no plugin system; `regex` crate only (no lookaround/backrefs).
- Paths in output exactly as given / discovered, never canonicalised.

## Review Focus

- Non-UTF-8 or unreadable file among good ones: other files still linted, error on stderr, exit 2 → Task 9 test `unreadable_file_reports_error_and_continues`.
- Empty file and file without trailing newline: path rules still report line 1; no panic on `lines[0]` → Task 5 test `path_rule_on_empty_file`.
- A pathological 10 MB single line: linear time → covered by `regex` choice; Task 2 test `very_long_line_is_fast` (< 1 s).
- `--select` with an unknown ID or tag: error naming it, exit 2, not silently empty → Task 8 test `unknown_selector_is_error`.
- Config in a parent directory above `.git` is not picked up → Task 7 test `discovery_stops_at_git_root`.

---

### Task 1: Workspace scaffold + CI

**Files:** Create `crates/salz_linter/{Cargo.toml,src/lib.rs}`, `crates/salz_workspace/{Cargo.toml,src/lib.rs}`, `.github/workflows/ci.yml`; Modify `crates/salz/Cargo.toml`, `crates/salz/src/main.rs`, root `Cargo.toml` (`[workspace.dependencies]`).

- [ ] Add the crates with workspace-inherited metadata; `salz` depends on both, `salz_workspace` on `salz_linter`.
- [ ] `main.rs`: clap `Cli { #[command(subcommand)] command: Command }`, `Command::{Check(CheckArgs), Rule(RuleArgs), Tag}`; `check` prints nothing and exits 0 for now.
- [ ] CI: on push/PR, ubuntu-latest, stable toolchain: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- [ ] Verify the three commands locally. Commit.

### Task 2: Linter core + rule 201 + minimal `check` + fixture harness

**Files:** `crates/salz_linter/src/{lib.rs,rule.rs,source.rs,noqa.rs,registry.rs,rules/mod.rs,rules/whitespace.rs}`, `crates/salz/src/{main.rs,output.rs}`, `crates/salz/tests/fixtures.rs`.

**Interfaces (produced):**
```rust
// salz_linter
pub enum Severity { Info, VeryLow, Low, Medium, High }          // Display: INFO, VERY_LOW, LOW, MEDIUM, HIGH
pub enum FileType { Sls, Jinja, Other }                          // FileType::from_path(&Path) (ext lower-cased)
pub enum Check {
    Line(fn(&str) -> bool),           // per line, comment lines skipped
    LineRaw(fn(&str) -> bool),        // same, on raw-blanked text
    Text(fn(&Source) -> Vec<Span>),   // whole file
    Path(fn(&Path) -> bool),          // file name; reported on line 1
}
pub struct Span { pub line: usize, pub first: usize, pub last: usize } // 1-based; noqa checked on first..=last
pub struct Rule { pub id: &'static str, pub short: &'static str, pub description: &'static str,
                  pub tags: &'static [&'static str], pub severity: Severity,
                  pub file_types: &'static [FileType] /* empty = all */, pub check: Check }
pub struct Source { /* normalised text + lines; Source::new(&str) */ pub fn lines(&self) -> &[String]; pub fn raw_blanked_lines(&self) -> &[String] }
pub struct Finding { pub rule: &'static Rule, pub line: usize, pub source_line: String }
pub fn all_rules() -> &'static [Rule];             // sorted by id
pub fn find_rule(id: &str) -> Option<&'static Rule>;
pub fn lint(path: &Path, source: &str, enabled: &[&'static Rule]) -> Vec<Finding>; // sorted (line, id)
```

- [ ] Tests first (`salz_linter`): `source_normalises_crlf_and_cr`, `source_keeps_bom`, `noqa_bare_suppresses_all`, `noqa_ids_space_colon_comma_variants` (`# noqa: 204 206`, `# noqa 204`, `# noqa:204`, `# noqa: 204,206`), `noqa_does_not_match_partial_id` (`# noqa: 2040` ≠ 204), `comment_lines_skipped_by_line_rules`, `one_finding_per_line`, `file_type_filtering`, `rule_201_*` (trailing space, tab, CRLF clean), `very_long_line_is_fast`.
- [ ] Implement; 201 = `line.trim_end() != line` on the normalised line.
- [ ] `salz check FILE... [--isolated] [--select IDS] [--output-format text|json]`: read each file, lint with the selected rules (all if none), print, exit 0/1/2. JSON keys: `id, message, filename, linenumber, line, severity`.
- [ ] Harness `fixtures.rs` (`harness = false`, libtest-mimic): one trial per fixture dir; runs `env!("CARGO_BIN_EXE_salz")` with cwd = case dir; rule dirs: `check --isolated --select <id> --output-format json <files>`; `_features`: `--config .salt-lint` if present else `--isolated`. Compare `(file,line,rule)` sets; on failure print missing/unexpected. A trial is marked *ignored* when its rule is not in `all_rules()`, and `_features` cases are ignored until listed in `const ENABLED_FEATURES: &[&str]` (removed in Task 8).
- [ ] Verify: `cargo test` → 201 trial passes, others ignored. Commit.

### Task 3: Simple line rules — 203, 204, 207, 208, 210, 212, 216, 217

**Files:** `crates/salz_linter/src/rules/{whitespace.rs,modes.rs,typos.rs}`, registry.

- [ ] Unit tests per rule from `docs/rules.md` (incl. 204 at 160/161 chars with `ä`, 210 time exclusion, 212 every listed code point).
- [ ] Implement; 207/208 use the compact regexes from `docs/rules.md`; 210 per the spec's rule notes.
- [ ] Verify fixtures for these IDs pass. Commit.

### Task 4: Jinja rules — raw blanking, 202, 206, 209, 211

- [ ] Tests: `raw_blocks_blanked_individually` (text between two blocks still checked), `raw_blank_keeps_line_numbers`, rule regex cases, 211 statement + no-space cases.
- [ ] Implement `Source::raw_blanked_lines` (non-greedy per block, `{%[+-]?\s?raw\s?[+-]?%}` … `{%[+-]?\s?endraw\s?[+-]?%}`) and the four rules. Commit.

### Task 5: Path rules — 205, 214

- [ ] Tests: `path_rule_on_empty_file`, `.SLS`, `.yml`, Jinja extensions pass 205, dotted names, `a.b.jinja` passes 214.
- [ ] Implement. Commit.

### Task 6: State-function and text rules — 213, 901, 902–915, 219

**Interfaces (produced):** `fn state_functions(src: &Source) -> Vec<StateFn { line: usize, indent: usize, name: &str }>` in `rules/states.rs` (definition in spec "Rule notes").

- [ ] Tests: two-/four-space styles, colon-less form, nested key not a state function, Jinja-only line between ID and function, 901 block ending at blank line and at dedent, 219 cases.
- [ ] Implement `state_functions`, 213 (`cmd.wait`), 902–915 (table of state names + deprecated-since), 901, 219 (Text, span = dash line..key line). Commit.

### Task 7: Configuration parsing (`salz_workspace`)

**Interfaces (produced):**
```rust
pub struct Settings { pub root: PathBuf, pub select: Vec<String>, pub ignore: Vec<String>,
                      pub exclude: Vec<String>, pub per_file_ignores: Vec<(String, Vec<String>)>,
                      pub verbosity: u8 }
pub enum ConfigError { Io{..}, Parse{path, message}, Unsupported{path, key, hint}, UnknownSelector{name} }
pub fn load_config(path: &Path) -> Result<(Settings, Vec<String> /*warnings*/), ConfigError>; // by file name: salz.toml | .salt-lint (any other name: try TOML, then YAML)
pub fn discover_config(start: &Path) -> (Option<PathBuf>, Vec<String>);
```
- [ ] Tests: toml round trip, unknown toml key error, `.salt-lint` mapping (tags/skip_list incl. ints and comma lists, exclude_paths, rules.<x>.ignore multi-line, verbosity), `json/severity/codeclimate` → warning, `rulesdir` → Unsupported, non-string `ignore` → Parse error, `discovery_stops_at_git_root`, `both_files_prefers_salz_toml_with_warning`.
- [ ] Implement. Commit.

### Task 8: Selection, excludes, per-file ignores; wire config into `check`

**Interfaces (produced):**
```rust
pub struct Overrides { pub select: Option<Vec<String>>, pub ignore: Vec<String>, pub exclude: Vec<String> }
pub struct Resolver; impl Resolver {
    pub fn new(settings: Settings, overrides: Overrides) -> Result<Self, ConfigError>; // validates selectors
    pub fn is_excluded(&self, path: &Path) -> bool;
    pub fn rules_for(&self, path: &Path) -> Vec<&'static Rule>;
}
```
- [ ] Tests: `unknown_selector_is_error`, select by tag/ID, ignore wins, CLI select replaces / ignore extends, gitignore patterns relative to `root` (`legacy/*.sls` not matching `legacy/sub/d.sls`, `excluded/` dir, bare file name at any depth).
- [ ] CLI: `--config`, `--isolated`, `-t/--select`, `-x/--ignore`, `--exclude`; discovery when neither given. Remove `ENABLED_FEATURES` gate: all `_features` trials run and pass. Commit.

### Task 9: File collection, stdin, errors, verbosity, colour

**Interfaces (produced):** `pub fn collect_files(args: &[String], resolver: &Resolver) -> (Vec<PathBuf>, Vec<CollectError>)` (`salz_workspace::files`).
- [ ] CLI tests (`crates/salz/tests/cli.rs`): default `.` recursion; dir walk finds `.sls/.jinja/.jinja2/.j2`, respects `.gitignore`, skips hidden; quoted glob expands; `-` reads stdin, `--stdin-filename` drives file type/205/214/ignores; `unreadable_file_reports_error_and_continues` (exit 2, findings for others printed); exit codes 0/1/2; `-q` suppresses summary; `-v` lists files on stderr; `NO_COLOR`.
- [ ] Implement with `ignore::WalkBuilder`, `globset` for globs, rayon for linting, sorted output. Commit.

### Task 10: `salz rule`, `salz tag`

- [ ] Tests: `rule 206` prints id, short, description, tags, severity, file types; `rule --all` lists all 32; unknown → exit 2; `tag` lists `deprecation`, `formatting`, `jinja` with IDs.
- [ ] Implement. Commit.

### Task 11: pre-commit hook, README, release workflow

- [ ] `.pre-commit-hooks.yaml` per spec; test it parses (YAML) in `cli.rs`.
- [ ] README: installation (release binary, `cargo install --git`), usage, configuration (`salz.toml` example, `.salt-lint` mapping table), pre-commit snippet, rule overview between `<!-- rules:start -->`/`<!-- rules:end -->`, generated from `all_rules()`; test `readme_rule_table_is_current` (prints the expected table on failure).
- [ ] `.github/workflows/release.yml`: on tag `v*`, matrix `x86_64-unknown-linux-musl` / `aarch64-unknown-linux-musl` (via `cross` for aarch64), `--release`, upload `salz-<target>.tar.gz` + sha256 to the GitHub release.
- [ ] Final: full verification, `tools/upstream-check` still green. Commit.
