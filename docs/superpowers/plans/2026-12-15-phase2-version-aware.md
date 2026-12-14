# Phase 2 – Version-aware checks Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** With `salt_version` set, `salz check` reports state modules the Salt version does not provide (301, with the extension that replaces them) and unknown functions of core state modules (302). It finds states by rendering SLS files with minijinja against Salt stubs and parsing the YAML.

**Architecture:** New crate `salz_salt` (embedded per-version data, extension list, shebang + Salt-tag rewriting, minijinja environment with stubs, YAML → `StateRef`s). `salz_linter` gains a `States` check kind, `Finding.detail` and `lint_with(…, &LintOptions)`; `salz_workspace` gains `salt_version`, `extensions` and `_states` discovery; the CLI gains `--salt-version`. A stdlib-only Python generator in `tools/salt-data/` produces the data from Salt's source.

**Tech Stack:** existing workspace (Rust 2024, clap, regex, serde, serde-saphyr, toml, ignore, rayon, libtest-mimic) + `minijinja` 3.1 (features: defaults + `loop_controls`, `fuel`) and `minijinja-contrib` 3.1 (`pycompat`); Python 3 stdlib (`ast`, `unittest`) for the generator.

**Spec:** `docs/superpowers/specs/2026-12-15-phase2-version-aware-design.md` (fixture semantics: `tests/fixtures/README.md`)

## Global Constraints

- Branch `phase2-version-aware`; GPG-signed commits; never disable signing.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` green after every commit; all Phase 1 fixtures and tests stay green unchanged.
- Exit codes unchanged (0/1/2). A render or YAML problem never produces a finding, never changes the exit code, never affects other rules.
- Supported versions exactly `3006` and `3008`; data generated from tags `v3006.31` and `v3008.6`. `"3008.6"` and integer `3008` are accepted, patch ignored.
- No network and no Python at lint time; the generator uses only the Python standard library; generated data is committed.
- Rules: 301 "State module not available in this Salt version", 302 "Unknown function of a state module"; tag `version`; severity HIGH; file type sls only; they run only when a Salt version is set.
- Detail messages exactly as in the spec ("Rules"); text output `path:line: ID [SEV] <short>: <detail>`, JSON `message` = `<short>: <detail>`; findings without detail print exactly as in Phase 1.
- Fixtures are the spec; a wrong fixture is fixed in its own commit, with the reason.
- Dependencies are added in the task that first uses them (cargo warns on unused ones).

## Review Focus

- SLS whose YAML is not a mapping (empty file, only comments, a list, a scalar): no states, no error → Task 4 test `non_mapping_yaml_yields_no_states`.
- A template that includes or imports itself (directly or via a cycle): a `RenderError`, no stack overflow or hang → Task 4 test `recursive_include_is_render_error`.
- A runaway loop (`{% for i in range(100000000) %}`): stops via minijinja fuel with a `RenderError` well under 1 s → Task 4 test `runaway_loop_hits_fuel_limit`.
- A template name escaping the project root (`{% include "../../etc/passwd" %}`): treated as missing, nothing outside the root is read → Task 4 test `template_outside_root_is_missing`.
- State IDs with regex metacharacters (`/etc/foo.conf`, `C:\path`, `foo[bar]`) when locating lines: escaped, correct line → Task 5 test `locate_escapes_state_id`.

---

### Task 1: Data generator and generated data

**Files:** Create `tools/salt-data/{generate.py,check.py,test_generate.py,README.md}`, `tools/salt-data/testdata/salt/states/*.py` (tiny fake Salt tree), `crates/salz_salt/data/{salt-3006.json,salt-3008.json,extensions.toml}`; Modify `.github/workflows/ci.yml` (step `python3 -m unittest discover -s tools/salt-data`).

**Interfaces (produced):** JSON per version, exactly the spec's shape: `{"salt_version": "3008.6", "commit": "<sha>", "states": {module: [sorted functions]}, "jinja": {"filters": [...], "tests": [...], "globals": [...]}}`, keys sorted. `extensions.toml`: one table per extension `[saltext-x] url = "…", states = [...]` plus `[removed] states = [...]`.

- [ ] Tests first (`test_generate.py`, against `testdata/`): `virtualname_overrides_file_stem`, `file_stem_without_virtualname`, `private_functions_skipped`, `func_alias_renames` (`list_` → `list`), `dunder_load_restricts`, `same_virtualname_merges_functions` (`x509.py` + `x509_v2.py`), `jinja_decorators_collected` (`@jinja_filter("to_bool")`, `@jinja_filter()` without name → function name, `@jinja_test`, `@jinja_global`), `output_is_sorted_and_stable`. Run `python3 -m unittest discover -s tools/salt-data` → FAIL (module missing).
- [ ] `generate.py --salt-checkout PATH --out FILE` or `--tag vX --out FILE` (sparse clone of `salt/` into a temp dir with `git clone --depth 1 --filter=blob:none --sparse`, `git sparse-checkout set --no-cone /salt/`). Module rules per spec "Data and generator"; Jinja names from `@jinja_filter/@jinja_test/@jinja_global` across `salt/**/*.py` plus `env.filters[...]`/`env.globals[...]`/`env.tests[...]` assignments in `salt/utils/templates.py`. → tests PASS.
- [ ] Generate `salt-3006.json` (`--tag v3006.31`) and `salt-3008.json` (`--tag v3008.6`).
- [ ] Research `extensions.toml`: list extension repos (`gh api orgs/salt-extensions/repos --paginate`, plus `saltstack/saltext-*`), and for each read `src/saltext/*/states/*.py` virtualnames (`__virtualname__` or stem). Every module in 3006 and not in 3008 goes either under the extension that provides it or under `[removed]`. Record the date and source in `tools/salt-data/README.md`.
- [ ] `check.py` (exit 1 listing unmapped modules; also fails on a module listed under two extensions) → exit 0.
- [ ] README documents regeneration. Verify, commit.

### Task 2: `salz_salt` crate — versions, data, extensions

**Files:** Create `crates/salz_salt/{Cargo.toml,src/lib.rs,src/data.rs}`; Modify root `Cargo.toml` (workspace member + `salz_salt` path dep).

**Interfaces (produced):**
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SaltVersion { V3006, V3008 }               // Display "3006"/"3008"; FromStr accepts "3006", "3008", "3008.6"
pub struct UnsupportedVersion(pub String);          // Display: `unsupported Salt version "3007" (supported: 3006, 3008)`
impl SaltVersion { pub const ALL: [SaltVersion; 2]; }
pub struct VersionData { /* parsed salt-<v>.json */ }
impl VersionData {
    pub fn salt_tag(&self) -> &str;                                   // "3008.6"
    pub fn functions(&self, module: &str) -> Option<&BTreeSet<String>>;
    pub fn jinja_filters(&self) -> &[String]; pub fn jinja_tests(&self) -> &[String]; pub fn jinja_globals(&self) -> &[String];
}
pub fn version_data(v: SaltVersion) -> &'static VersionData;          // include_str! + OnceLock
pub struct Extensions { /* parsed extensions.toml */ }
impl Extensions {
    pub fn provider_of(&self, module: &str) -> Option<&str>;          // "saltext-docker"
    pub fn modules_of(&self, extension: &str) -> Option<&[String]>;   // None = unknown extension
    pub fn is_removed(&self, module: &str) -> bool;
}
pub fn extensions() -> &'static Extensions;
```
- [ ] Tests: `parses_major_and_patch` (`"3008.6"` → V3008), `rejects_3007_with_supported_list`, `docker_container_in_3006_not_3008`, `file_managed_in_both`, `docker_container_provided_by_saltext_docker`, `every_removed_module_is_mapped` (same rule as `check.py`), `data_tags_are_pinned` (`"3006.31"`, `"3008.6"`). → FAIL.
- [ ] Implement (serde + serde_json + toml). → PASS. Commit.

### Task 3: Shebang and Salt-tag rewriting

**Files:** Create `crates/salz_salt/src/preprocess.rs`.

**Interfaces (produced):**
```rust
pub enum Renderer { JinjaYaml, Yaml, Unsupported(String) }   // Unsupported carries the shebang text
pub fn renderer_for(source: &str) -> Renderer;               // first line `#!…`; none/`jinja|yaml`/`yaml|jinja`/`jinja` → JinjaYaml; `yaml` → Yaml
pub fn rewrite_salt_tags(source: &str) -> String;            // same number of lines as input, always
```
- [ ] Tests: `no_shebang_is_jinja_yaml`, `py_shebang_unsupported`, `yaml_shebang_is_yaml`, `import_yaml_becomes_set` (`{% import_yaml "defaults.yaml" as d %}` → `{% set d = salz_import("defaults.yaml", "yaml") %}`, also `import_json`/`import_text`), `load_block_becomes_set_block` (`{% load_yaml as x %}` … `{% endload %}` → `{% set x %}` … `{% endset %}{% set x = x | load_yaml %}`), `profile_tags_removed`, `whitespace_control_kept` (`{%- import_yaml … -%}`), `line_count_preserved` (property over all the above inputs), `tags_inside_raw_untouched`. → FAIL.
- [ ] Implement with `regex` (no lookaround); the shebang line itself is blanked before rendering (kept as an empty line). → PASS. Commit.

### Task 4: Render environment, stubs, state extraction

**Files:** Create `crates/salz_salt/src/{render.rs,stubs.rs,states.rs}`; Modify `crates/salz_salt/Cargo.toml` (+ `minijinja`, `minijinja-contrib`, `serde-saphyr`).

**Interfaces (produced):**
```rust
pub struct RenderEnv { /* root, version, lazily built minijinja::Environment<'static> (OnceLock) */ }
impl RenderEnv { pub fn new(root: PathBuf, version: SaltVersion) -> Self; }   // Send + Sync, shared across rayon threads
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateRef { pub id: String, pub module: String, pub function: Option<String> }
#[derive(Debug)] pub enum RenderError { Unsupported(String), Jinja(String), Yaml(String) }  // Display: "unsupported renderer #!py" / "jinja: <msg>" / "yaml: <msg>"
pub fn extract_states(path: &Path, source: &str, env: &RenderEnv) -> Result<Vec<StateRef>, RenderError>;
```
Behaviour per spec "The render pipeline" and "What counts as a state": `UndefinedBehavior::Chainable`; `pycompat` unknown-method callback; fuel limit 50 000 000; loader confined to `root` (canonicalised prefix check; outside → missing → empty template); `pillar`/`grains` objects with `.get(key, default=None)`; `salt` object whose items and attributes are callables returning undefined; `opts`, `saltenv`, `sls`, `slspath`, `tpldir`, `tplpath`, `tplfile` from `path` relative to `root`; every Jinja name from `version_data(v)` registered as pass-through filter / false test / undefined global, then real `load_yaml`, `load_json`, `yaml`, `json`, `tojson`, and the `salz_import` global. `path` is given as passed to the CLI; `source` is already normalised (Phase 1 `Source`).

- [ ] Tests (each renders a small source with a temp-dir root): `literal_state`, `short_form_function_from_list` (`pkg:` / `- installed`), `module_without_function`, `extend_states_included`, `include_and_exclude_skipped`, `dunder_keys_skipped`, `loop_over_literal_list_generates_states`, `pillar_get_returns_default`, `salt_call_is_harmless` (`{% set x = salt['cmd.run']('id') %}`), `unknown_salt_filter_passes_through` (`{{ "a" | to_bool }}`), `import_yaml_relative_to_template`, `from_map_jinja_import`, `missing_import_renders_empty`, `py_shebang_is_unsupported_error`, `invalid_yaml_is_yaml_error`, plus the Review Focus tests `non_mapping_yaml_yields_no_states`, `recursive_include_is_render_error`, `runaway_loop_hits_fuel_limit` (< 1 s), `template_outside_root_is_missing`. → FAIL.
- [ ] Implement. → PASS. Commit.

### Task 5: Rules 301/302 in `salz_linter`

**Files:** Create `crates/salz_linter/src/{version.rs,locate.rs,rules/version.rs}`; Modify `crates/salz_linter/src/{lib.rs,rule.rs,registry.rs}`, `crates/salz_linter/Cargo.toml` (+ `salz_salt`).

**Interfaces (produced):**
```rust
pub struct VersionContext {
    pub version: SaltVersion,
    pub extensions: Vec<String>,            // declared, as written
    pub custom_modules: BTreeSet<String>,   // from _states
    pub render: RenderEnv,
}
#[derive(Default)] pub struct LintOptions<'a> { pub version: Option<&'a VersionContext> }
pub struct Finding { pub rule: &'static Rule, pub line: usize, pub source_line: String, pub detail: Option<String> } // detail added
pub enum Check { /* existing variants */, States(fn(&StateRef, &VersionContext) -> Option<StateIssue>) }
pub struct StateIssue { pub detail: String, pub at_function: bool } // at_function: locate the function line, else the module line
pub fn lint(path: &Path, text: &str, enabled: &[&'static Rule]) -> Vec<Finding>;   // unchanged: lint_with(.., &LintOptions::default()).0
pub fn lint_with(path: &Path, text: &str, enabled: &[&'static Rule], opts: &LintOptions) -> (Vec<Finding>, Option<RenderError>);
pub fn locate_state(lines: &[String], state: &StateRef) -> usize;   // in locate.rs, algorithm = spec "Finding the line"
```
`lint_with` calls `extract_states` at most once per file, only if `opts.version` is `Some` and a `States` rule applies; on `Err` it skips `States` rules and returns the error. Findings are deduplicated by `(line, rule)`; `# noqa` is checked on the reported line.

- [ ] Tests (`rules/version.rs`, `locate.rs`, `lib.rs`): 301 `moved_module_names_extension` (exact detail text from the spec), `removed_module_says_removed_after`, `newer_module_on_3006_says_added_in` (`ssh_pki` exists only in 3008: `ssh_pki is not part of Salt 3006 (added in 3008)`), `declared_extension_silences`, `custom_module_silences`, `unknown_module_is_silent`; 302 `typo_suggests_function` (`file.manged` → `; did you mean managed?`), `no_suggestion_when_ambiguous_or_far`, `function_in_other_version_says_so`, `custom_or_extension_module_functions_unchecked`; lint-level `states_rules_skipped_without_version`, `render_error_returned_not_reported`, `noqa_on_located_line`, `duplicate_loop_states_one_finding`, `crlf_source_renders`; locate `literal_function_line`, `short_form_module_line`, `search_starts_at_id`, `falls_back_to_id_then_line_1`, Review Focus `locate_escapes_state_id`. → FAIL.
- [ ] Implement (edit distance: plain Levenshtein ≤ 2, unique best). Register 301/302 (`file_types: &[FileType::Sls]`, tags `&["version"]`). Update `salz tag` CLI test expectation and the README rule table (`readme_rule_table_is_current` prints it) in this commit. → PASS, full suite green. Commit.

### Task 6: Configuration and `_states` discovery

**Files:** Create `crates/salz_workspace/src/custom_states.rs`; Modify `crates/salz_workspace/src/{config.rs,resolver.rs,lib.rs}`, `crates/salz_workspace/Cargo.toml` (+ `salz_salt`).

**Interfaces (produced):**
```rust
// Settings gains:
pub salt_version: Option<String>,   // raw; validated in Resolver::new
pub extensions: Vec<String>,
// Overrides gains:
pub salt_version: Option<String>,   // CLI wins over config
// ConfigError gains:
UnsupportedSaltVersion(UnsupportedVersion),   // exit 2
// Resolver gains:
pub fn version_context(&self) -> Option<&VersionContext>;
pub fn discover_custom_modules(root: &Path, resolver: &Resolver) -> BTreeSet<String>; // custom_states.rs
```
`salz.toml` `salt_version` accepts a string or an integer (serde untagged). `Resolver::new` builds the context only if a version is set **and** 301 or 302 is selected (before per-file ignores); discovery honours `.gitignore` and `is_excluded`; `RenderEnv` root = `settings.root`. Warnings: unknown extension (`unknown Salt extension "saltext-foo"; it provides no modules`), and 301/302 or tag `version` named in select without a version (`rules 301 and 302 need a Salt version (salt_version or --salt-version)`).

- [ ] Tests: `salz_toml_salt_version_string_and_int`, `cli_salt_version_overrides_config`, `unsupported_salt_version_is_error`, `unknown_extension_warns`, `version_rules_selected_without_version_warns`, `no_context_when_version_rules_deselected`, `custom_states_virtualname_and_stem`, `custom_states_respects_gitignore_and_exclude`, `salt_lint_has_no_salt_version` (key in `.salt-lint` → existing unknown-key warning). → FAIL.
- [ ] Implement. → PASS. Commit.

### Task 7: CLI, output, harness, fixtures

**Files:** Modify `crates/salz/src/{main.rs,output.rs}`, `crates/salz/tests/{fixtures.rs,cli.rs}`, `tests/fixtures/README.md`, `tools/upstream-check/{check.py,README.md}`; Create `tests/fixtures/301/…`, `tests/fixtures/302/…`, `tests/fixtures/_features/{extensions_declared,custom_states,render_skipped}/…`.

- [ ] CLI: `--salt-version <VERSION>` → `Overrides.salt_version`; lint via `lint_with` with `resolver.version_context()`; render errors printed to stderr as `path: not rendered: <reason>` only when verbosity ≥ 1.
- [ ] Output: text appends `: <detail>`; JSON `message` = `<short>: <detail>`; no detail → unchanged. CLI tests `detail_in_text_and_json`, `render_error_only_with_verbose`, `salt_version_flag_rejects_3007` (exit 2). → FAIL, then implement → PASS.
- [ ] Harness: `expected.json` optional `"salt_version"` → `--salt-version`; a `_features` case with `salz.toml` uses `--config salz.toml`; `salz.toml` is not linted. Fixture README documents both.
- [ ] Fixtures (each `fail/` file with its `origin`, all `salz (own edge case)`): 301 moved module (docker_container), removed module, short form, `extend`, generated in a loop over a literal list, inside `{% from "map.jinja" import … %}` usage, after `{% import_yaml %}` and `{% load_yaml %}` blocks, with a missing import, `ssh_pki` with `salt_version` 3006 (added later), `# noqa: 301`; 301 `pass/`: core module, module from `_states`-free unknown name; 302 typo, function from the other version, `pass/` valid functions; `_features/extensions_declared` (salz.toml with `saltext-docker`), `_features/custom_states` (`_states/mymod.py` with and without `__virtualname__`, lint-clean Python), `_features/render_skipped` (`#!py` file and a broken-Jinja file: no 301/302 findings, other rules still report). Run → all trials pass.
- [ ] `tools/upstream-check`: rule dirs whose rule salt-lint lacks, and `_features` cases with `salz.toml`, are reported `salz-only` and not run; exit 0. Commit.

### Task 8: Docs, performance, final checks

**Files:** Modify `README.md`, `docs/rules.md`, `THIRD_PARTY_NOTICES.md` (only if extension data needs attribution — Salt is Apache-2.0: add a note that the module lists are derived from Salt's source).

- [ ] README: "Salt version checks" section (`salt_version`, `--salt-version`, `extensions`, `_states`, what is skipped and why, `-v` render messages); `docs/rules.md`: rows for 301/302 marked salz-only, plus the stub and line-location semantics.
- [ ] Performance: release build, Phase 1 benchmark tree (2,000 files built from fixtures; regenerate if the scratch copy is gone) with `--salt-version 3008`: < 1 s; without the flag: within noise of Phase 1 (0.31 s). Record numbers in the commit message.
- [ ] Final: `cargo fmt --check`, clippy, `cargo test`, `python3 -m unittest discover -s tools/salt-data`, `python3 tools/salt-data/check.py`, upstream-check exit 0. Commit.
