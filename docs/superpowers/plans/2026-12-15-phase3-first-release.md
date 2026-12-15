# Phase 3: First Release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship salz v0.1.0. That means working CI and release workflows, a
`file_roots` setting, the two deferred fixes, and a field test on public
formulas with every wrong 301/302 fixed.

**Architecture:**
- The workflows use only GitHub-owned actions, each pinned to a commit SHA.
  Everything else runs as shell commands.
- `file_roots` reaches `RenderEnv` through `Settings` and the `Resolver`.
  The loader searches the roots in order, and a linted file is named
  relative to the first root that contains it.
- The field test is a stdlib Python tool next to `tools/salt-data`.
- The public steps (merge, visibility, tag) come after the final review,
  and each one is asked for.

**Tech Stack:** Rust 2024 workspace (`salz`, `salz_workspace`, `salz_linter`,
`salz_salt`), minijinja 3.1, GitHub Actions, `cross`, Python 3 stdlib, `gh`.

**Spec:** `docs/superpowers/specs/2026-12-15-phase3-first-release-design.md`

## Global Constraints

- Everything stays green: `cargo fmt --all --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test --all`,
  `python3 -m unittest discover -s tools/salt-data`,
  `python3 tools/salt-data/check.py`.
- Commits are small and GPG-signed. Never disable signing.
- Work on branch `phase3-first-release`, cut from `main`.
- Nothing is pushed, merged, made public or tagged without asking at that
  moment. Each such step below says **ASK**.
- Supported Salt versions stay 3006 and 3008.
- Action policy for `veedel-oss`:
  - only GitHub-owned and verified-creator actions are allowed;
  - every `uses:` names a full 40-character commit SHA;
  - `dtolnay/rust-toolchain`, `Swatinem/rust-cache` and
    `softprops/action-gh-release` are not allowed.
- No code from field-test formulas goes into this repository. Fixtures are
  minimal reproductions written by us, with origin
  `salz (field test: <repo>)`.
- Spec values:
  - `file_roots` defaults to `["."]`, relative to the configuration file's
    directory;
  - missing-root warning: `file_roots entry "x" does not exist`;
  - release targets: `x86_64-unknown-linux-musl` and
    `aarch64-unknown-linux-musl`.

## Review Focus

1. **A linted file reached through a relative path from a subdirectory, or
   through `--stdin-filename`, that lies under a file root.** It must be
   named relative to that root, and its imports must resolve. Pinned by
   Task 3 `stdin_filename_named_from_file_root`.
2. **Overlapping roots** (`[".", "salt"]`). The first root containing the
   file names it, so `salt/nginx/init.sls` is `sls = salt.nginx.init`, as in
   Salt. Pinned by Task 2 `overlapping_roots_first_one_names_the_file`.
3. **Block scalars at the end of a file, block scalars with blank lines
   inside, and `- |` list items.** None of their content may be matched.
   Pinned by Task 4 `block_scalar_edges`.
4. **A directory-only exclude pattern (`vendor/`)** must stop the `_states`
   walk at that directory. Pinned by Task 5
   `excluded_states_dir_pattern_with_trailing_slash`.
5. **A manual or branch-triggered release run must never publish a
   release.** Pinned by Task 1 step 5: the publish job is skipped on the
   branch run.

---

### Task 1: Workflows under the organisation's action policy

**Files:**
- Modify: `.github/workflows/ci.yml`
- Modify: `.github/workflows/release.yml`

**Interfaces:**
- Consumes: nothing.
- Produces: CI on every branch push and pull request. A release build on
  `v*` tags, on `workflow_dispatch`, and on branch pushes that change
  `release.yml`. Only `v*` tags publish.

- [ ] **Step 1: Resolve the action SHAs**

  For the latest release tag of `actions/checkout`, `actions/cache`,
  `actions/upload-artifact` and `actions/download-artifact`, get the commit
  SHA with `gh api repos/<owner>/<repo>/git/ref/tags/<tag>`. Dereference
  annotated tags through `git/tags/<sha>`.

- [ ] **Step 2: Rewrite `ci.yml`**

  - Triggers: `push` (branches `["**"]`) and `pull_request`.
  - Steps:
    1. checkout;
    2. `rustup toolchain install stable --profile minimal --component rustfmt,clippy && rustup default stable`;
    3. `actions/cache` on `~/.cargo/registry`, `~/.cargo/git` and `target`,
       with key `${{ runner.os }}-cargo-${{ hashFiles('Cargo.lock') }}`;
    4. the same five commands as today: fmt, clippy, test, and the two
       salt-data checks.

- [ ] **Step 3: Rewrite `release.yml`**

  - Triggers:
    ```yaml
    on:
      push:
        tags: ["v*"]
        branches: ["**"]
        paths: [".github/workflows/release.yml"]
      workflow_dispatch:
    ```
    Path filters are not evaluated for tag pushes, so every `v*` tag still
    builds.
  - Build job:
    - the same matrix as today;
    - `rustup target add ${{ matrix.target }}`;
    - `cargo install cross --locked --version 0.2.5`;
    - the same `cross build` and packaging as today;
    - a new step that fails unless
      `file target/<target>/release/salz` contains `statically linked` or
      `static-pie linked`;
    - `actions/upload-artifact`.
  - Publish job:
    - `if: startsWith(github.ref, 'refs/tags/v')`;
    - `actions/download-artifact` with `merge-multiple: true`;
    - `gh release create "$GITHUB_REF_NAME" --verify-tag --generate-notes --notes "Field test results: https://github.com/${{ github.repository }}/blob/$GITHUB_REF_NAME/docs/field-test.md" salz-*.tar.gz*`,
      with `GH_TOKEN: ${{ github.token }}` and
      `GH_REPO: ${{ github.repository }}`. `--notes` is prepended to the
      generated notes.
  - `permissions: contents: write` only on the publish job; `contents: read`
    at the top.

- [ ] **Step 4: Check pinning locally**

  Run:
  `grep -hE '^\s*-?\s*uses:' .github/workflows/*.yml | grep -vE '@[0-9a-f]{40} # v[0-9]'`

  Expected: no output. Every action is pinned, with its tag in a comment.

- [ ] **Step 5: Commit, then ASK to push, then verify on GitHub**

  ```bash
  git commit -m "ci: pin GitHub-owned actions by SHA, drop third-party actions" -- .github/workflows
  ```

  **ASK** to push `phase3-first-release` to `origin` (`veedel-oss/salz`).

  After the push, run `gh run list -R veedel-oss/salz --branch phase3-first-release`.

  Expected: CI `success`, and Release `success` with the publish job
  `skipped`. Then `gh run view <release-run> --log` shows both
  `statically linked` checks passing.

---

### Task 2: File roots in the renderer

**Files:**
- Modify: `crates/salz_salt/src/render.rs`
- Test: `crates/salz_salt/src/states.rs` (tests module)

**Interfaces:**
- Consumes: the existing `RenderEnv::new(root: PathBuf, version: SaltVersion)`.
- Produces:
  - `RenderEnv::with_file_roots(project_root: PathBuf, file_roots: Vec<PathBuf>, version: SaltVersion) -> RenderEnv`;
  - `RenderEnv::new(root, version)` becomes
    `with_file_roots(root.clone(), vec![root], version)`.

- [ ] **Step 1: Write the failing tests**

  Add `fn roots_env(&self, roots: &[&str]) -> RenderEnv` to `Fixture`, with
  roots relative to the fixture directory. Then add these tests:

  ```rust
  #[test] fn file_roots_first_root_wins()
  // a/m.jinja: {% set x = 'one' %}   b/m.jinja: {% set x = 'two' %}
  // roots [a, b]; a.sls "{% from 'm.jinja' import x %}\n{{ x }}:\n  pkg.installed: []\n"
  // → [state("one", "pkg", Some("installed"))]

  #[test] fn import_found_in_later_root()
  // roots [a, b], only b/m.jinja → id "two"

  #[test] fn file_roots_name_files_relative_to_their_root()
  // roots [salt]; path salt/nginx/init.sls, source "{{ sls }}-{{ tpldir }}:\n  pkg.installed: []\n"
  // → id "nginx-nginx"

  #[test] fn relative_import_inside_a_root()
  // roots [salt]; salt/nginx/map.jinja sets x = 'web';
  // salt/nginx/init.sls "{% from './map.jinja' import x %}\n{{ x }}:\n  pkg.installed: []\n" → id "web"

  #[test] fn file_roots_confine_each_root()
  // roots [salt]; secret.jinja at the fixture top: "{% set leaked = 'yes' %}"
  // salt/a.sls "{% from '../secret.jinja' import leaked %}\nx{{ leaked }}:\n  pkg.installed: []\n" → id "x"

  #[test] fn file_outside_roots_named_from_project_root()
  // roots [salt]; other/x.sls "{{ sls }}:\n  pkg.installed: []\n" → id "other.x"

  #[test] fn overlapping_roots_first_one_names_the_file()
  // roots [".", "salt"]; salt/nginx/init.sls "{{ sls }}:\n..." → id "salt.nginx.init"
  ```

- [ ] **Step 2: Run them and watch them fail**

  Run: `cargo test -p salz_salt --lib file_roots import_found relative_import overlapping_roots file_outside_roots`

  Expected: compile error, because `with_file_roots` does not exist yet.

- [ ] **Step 3: Implement `RenderEnv::with_file_roots`**

  - `RenderEnv` stores `project_root` and `file_roots`.
  - `template_name(path)` strips the first file root that contains the
    path (the lexical and the absolute comparison, as today), else the
    project root, else keeps the path.
  - The loader canonicalises each root once (skipping roots that do not
    exist). `load_template` tries the roots in order and returns the first
    file whose canonical path `starts_with` that root. Confinement per root
    is unchanged.

- [ ] **Step 4: Run all salz_salt tests**

  Run: `cargo test -p salz_salt`

  Expected: all pass, including the existing root and symlink tests.

- [ ] **Step 5: Commit**

  ```bash
  git commit -m "feat(salt): search templates in several file roots" -- crates/salz_salt/src
  ```

---

### Task 3: `file_roots` setting

**Files:**
- Modify: `crates/salz_workspace/src/config.rs`
- Modify: `crates/salz_workspace/src/resolver.rs`
- Modify: `crates/salz/tests/cli.rs`
- Create: `tests/fixtures/_features/file_roots/`, containing:
  - `salz.toml`
  - `salt/nginx/map.jinja`
  - `salt/nginx/init.sls`
  - `expected.json`
- Modify: `README.md` (configuration example and the "Salt version checks"
  paragraph on template lookup)
- Modify: `docs/rules.md` (states-engine paragraph on where templates load
  from)

**Interfaces:**
- Consumes: `RenderEnv::with_file_roots` (Task 2).
- Produces:
  - `Settings.file_roots: Vec<String>`, default `vec![".".to_owned()]`;
  - in `SalzToml`, `file_roots: Option<Vec<String>>`;
  - `.salt-lint` is unchanged: the key gets its existing unknown-key
    warning.

- [ ] **Step 1: Write the failing tests**

  - `config.rs` — `salz_toml_file_roots`:
    - `file_roots = ["salt", "formulas/nginx-formula"]` gives
      `s.file_roots == ["salt", "formulas/nginx-formula"]`;
    - an empty `salz.toml` gives `["."]`.
  - `resolver.rs` — `missing_file_root_warns`:
    - settings with `file_roots = ["nope"]`, `salt_version = Some("3008")`;
    - `resolver.warnings()` contains exactly
      `file_roots entry "nope" does not exist`.
  - Fixture `_features/file_roots`:
    - `salz.toml`:
      ```toml
      salt_version = "3008"
      file_roots = ["salt"]
      select = ["version"]
      ```
    - `salt/nginx/map.jinja`: `{% set container = "docker_container.running" %}`
    - `salt/nginx/init.sls`:
      ```
      {% from "nginx/map.jinja" import container %}
      web:
        {{ container }}:
          - image: nginx
      ```
      The module name only appears if the import resolves.
    - `expected.json`: one finding, `salt/nginx/init.sls`, rule 301,
      line 2. The module name exists only after rendering, so the locator
      falls back to the state-ID line. Description: "Templates are found in
      file_roots". Origin `salz (own edge case)`.
  - `cli.rs` — `stdin_filename_named_from_file_root`:
    - same tree as the fixture, in a tempdir;
    - stdin is the `init.sls` text, run with
      `check --stdin-filename salt/nginx/init.sls -`;
    - expect exit code 1 and stdout containing `301`.

- [ ] **Step 2: Run them and watch them fail**

  Run: `cargo test --all file_roots missing_file_root stdin_filename_named_from_file_root`

  Expected:
  - compile errors in `config.rs` and `resolver.rs` (no `file_roots`);
  - the fixture fails with the 301 missing.

- [ ] **Step 3: Implement**

  - Parse `file_roots` in `parse_salz_toml`.
  - In `Resolver::new`, map each root with `root.join(r)` and push the
    warning for each one that is not a directory. Warn whether or not a
    version is set, like the unknown-extension warning.
  - Pass the roots to `RenderEnv::with_file_roots(root.clone(), roots, version)`.

- [ ] **Step 4: Update the docs, then run the whole suite**

  - README: add `file_roots = ["salt"]` with a comment to the example, and
    say that templates are searched in `file_roots` (default: the
    configuration file's directory).
  - `rules.md`: the same, in the states-engine paragraph.

  Run: the Global Constraints commands. Expected: all green.

- [ ] **Step 5: Commit**

  ```bash
  git commit -m "feat(config): file_roots setting for template lookup" -- crates README.md docs/rules.md tests/fixtures/_features/file_roots
  ```

---

### Task 4: The locator ignores block scalars

**Files:**
- Modify: `crates/salz_linter/src/locate.rs`
- Create: `tests/fixtures/301/fail/block_scalar.sls`
- Create: `tests/fixtures/301/pass/noqa_after_block_scalar.sls`
- Modify: `tests/fixtures/301/expected.json`

**Interfaces:**
- Consumes: `locate_state(lines: &[String], state: &StateRef, at_function: bool) -> usize`
  (unchanged signature).
- Produces: nothing new for other tasks.

- [ ] **Step 1: Write the failing tests**

  ```rust
  #[test]
  fn locate_skips_block_scalars() {
      let text = lines("web:\n  file.managed:\n    - contents: |\n        docker_container.running:\n  docker_container.running: []\n");
      assert_eq!(locate_state(&text, &state("web", "docker_container", Some("running")), false), 5);
  }

  #[test]
  fn block_scalar_edges() {
      // `key: >-` with a blank line inside the scalar, then the state → its real line
      // `- |2` list item whose text holds `pkg.installed` → not matched
      // a block scalar running to the end of the file, with the state only
      //   inside it → falls back to the ID line
  }
  ```

  Write each `block_scalar_edges` case as its own `assert_eq!`, with the
  line numbers of the input written there.

  Fixtures:
  - `fail/block_scalar.sls` is the reviewer's example (expected: line 5,
    rule 301).
  - `pass/noqa_after_block_scalar.sls` is the same text with ` # noqa: 301`
    on line 5.
  - Both get origin `salz (final review: block scalars)` in
    `expected.json`.

- [ ] **Step 2: Run them and watch them fail**

  Run: `cargo test -p salz_linter locate && cargo test --test fixtures`

  Expected:
  - `locate_skips_block_scalars` returns 4;
  - the 301 fixture reports line 4 instead of line 5.

- [ ] **Step 3: Implement**

  Add `fn in_block_scalar(lines: &[String]) -> Vec<bool>` in `locate.rs`:
  - A line whose value (after `key:` or `- `) matches
    `^[|>][-+0-9]*\s*(#.*)?$` opens a block scalar at that line's
    indentation.
  - The following lines are inside it while they are blank or indented
    deeper than the opening line.

  The `find` closure in `locate_state` skips lines marked inside.

- [ ] **Step 4: Run the suite**

  Run: the Global Constraints commands. Expected: all green.

- [ ] **Step 5: Commit**

  ```bash
  git commit -m "fix(linter): never place a finding inside a block scalar" -- crates/salz_linter tests/fixtures/301
  ```

---

### Task 5: `_states` discovery skips excluded directories

**Files:**
- Modify: `crates/salz_workspace/src/custom_states.rs`
- Modify: `crates/salz_workspace/src/resolver.rs`

**Interfaces:**
- Produces:
  `discover_custom_modules(root: &Path, is_excluded: impl Fn(&Path, bool) -> bool) -> BTreeSet<String>`.
  The second argument is `is_dir`.

- [ ] **Step 1: Write the failing tests**

  - `custom_states.rs` — `excluded_directories_are_not_walked`:
    - files: `vendor/deep/_states/x.py`, `_states/y.py`;
    - the closure records every path it is asked about and returns
      `p.ends_with("vendor")`;
    - assert the result is `{"y"}`;
    - assert no recorded path is below `root/vendor/`.
  - `resolver.rs` — `excluded_states_dir_pattern_with_trailing_slash`:
    - settings with `exclude = ["vendor/"]`, `salt_version = Some("3008")`,
      and `vendor/_states/docker_container.py`;
    - assert `version_context().unwrap().custom_modules` does not contain
      `docker_container`.

- [ ] **Step 2: Run them and watch them fail**

  Run: `cargo test -p salz_workspace excluded_`

  Expected: compile error (the closure arity), then the first test fails
  with recorded paths under `vendor/`.

- [ ] **Step 3: Implement**

  - Use `WalkBuilder::filter_entry`, calling `is_excluded(path, is_dir)` on
    every entry; return `false` to prune.
  - In the resolver, add
    `fn is_match_entry(matcher: &Gitignore, path: &Path, is_dir: bool) -> bool`.
    It is `is_match` with `is_dir` passed to `matched_path_or_any_parents`.
    The `_states` closure uses it.

- [ ] **Step 4: Run the suite**

  Run: the Global Constraints commands. Expected: all green.

- [ ] **Step 5: Commit**

  ```bash
  git commit -m "perf(workspace): prune excluded directories when discovering _states" -- crates/salz_workspace
  ```

---

### Task 6: Field test on public formulas

**Files:**
- Create: `tools/field-test/repos.toml`
- Create: `tools/field-test/run.py`
- Create: `tools/field-test/test_run.py`
- Create: `tools/field-test/README.md`
- Create: `docs/field-test.md`
- Modify: `.github/workflows/ci.yml` (add
  `python3 -m unittest discover -s tools/field-test`)
- Created as needed: fixtures and unit tests for each fix (Step 6)

**Interfaces:**
- Consumes: the `salz` binary. Its JSON finding keys are `filename`, `id`,
  `linenumber`, `message`. With `-v`, stderr has
  `<path>: not rendered: <reason>` lines.
- Produces: `run.py --salz PATH --work DIR [--repo NAME]`.

- [ ] **Step 1: Write the failing script tests**

  - `test_parse_failure`:
    `parse_failure("nginx/init.sls: not rendered: jinja: unknown filter: filter nope is unknown (in nginx/map.jinja:3)")`
    returns
    `("nginx/init.sls", "jinja: unknown filter: filter nope is unknown")`.
    The `(in …)` location is removed.
  - `test_group_failures`: three lines, two with the same reason, give
    `[("jinja: …", 2), ("yaml: …", 1)]`, most frequent first.

- [ ] **Step 2: Run them and watch them fail**

  Run: `python3 -m unittest discover -s tools/field-test`

  Expected: `ModuleNotFoundError` / `ImportError` for `run`.

- [ ] **Step 3: Write `repos.toml` and `run.py`**

  - `repos.toml` has `[[repo]]` entries with `name`, `url`, `commit` and
    `file_roots` (default `["."]`).
    - Start with these `saltstack-formulas` repos: `nginx-formula`,
      `salt-formula`, `users-formula`, `openssh-formula`,
      `docker-formula`, `postgres-formula`, `apache-formula`,
      `sysctl-formula`.
    - Pin each one to its default branch's head at the time of the run.
  - `run.py`, per repository:
    1. `git clone --filter=blob:none` and check out the pinned commit
       inside `--work`;
    2. write `<clone>/salz-field-test.toml` with `file_roots` and
       `select = ["version"]`;
    3. for 3006 and 3008, run
       `salz check -v --output-format json --config <clone>/salz-field-test.toml --salt-version <v> .`
       from the clone;
    4. print the SLS count, the rendered count, the 301/302 findings
       (`file:line message`), and the grouped render failures.
  - Stdlib only (`tomllib`, `subprocess`, `json`).

  Run: `python3 -m unittest discover -s tools/field-test`. Expected: OK.

- [ ] **Step 4: Run the field test**

  Run:
  `cargo build --release && python3 tools/field-test/run.py --salz target/release/salz --work /tmp/claude-1000/s/634040207356/scratchpad/field`

  Expected: a summary for all 8 repositories and both versions.

- [ ] **Step 5: Judge every 301/302 finding**

  Check each finding against the Salt source at the data's tag:
  - `salt/states/<module>.py` at v3006.31 or v3008.6;
  - `extensions.toml`.

  Ledger each one as `Field: <repo> <file:line> <id> — correct|wrong — <reason>`.

- [ ] **Step 6: Fix every wrong finding, and cheap render failures caused by salz's stand-ins**

  For each wrong finding:
  1. write a minimal fixture we author ourselves under
     `tests/fixtures/<301|302>/pass/<name>.sls`, with origin
     `salz (field test: <repo>)`, or a `states.rs` unit test for render
     behaviour;
  2. watch it fail;
  3. fix it;
  4. run the suite;
  5. make a separate signed commit `fix(...): <what> (field test)`.

  A render failure counts as cheap when the fix is one stub or filter
  behaviour. Otherwise it goes into `docs/field-test.md` as a known limit.

  Then re-run Step 4. Expected: no finding judged wrong remains.

- [ ] **Step 7: Write `docs/field-test.md` and the tool README**

  `docs/field-test.md` records:
  - the date and the salz commit;
  - the table of repository, commit, SLS files, rendered, 301 and 302 per
    version;
  - the correct findings as examples;
  - the render-failure reasons with counts (known limits).

  `tools/field-test/README.md` says how to run it.

  Add the `unittest` line to `ci.yml`.

- [ ] **Step 8: Commit**

  ```bash
  git commit -m "tools: field test on public Salt formulas" -- tools/field-test docs/field-test.md .github/workflows/ci.yml
  ```

---

### Task 7: Release preparation

**Files:**
- Modify: `docs/rules.md` ("Since" of 301 and 302: `unreleased` becomes
  `0.1.0`)
- Create: `CHANGELOG.md`
- Modify: `README.md` (link to `docs/field-test.md` under "Salt version
  checks")

**Interfaces:** none.

- [ ] **Step 1: Check that the version is right**

  Run: `cargo run -q -p salz -- --version`

  Expected: `salz 0.1.0`.

- [ ] **Step 2: Write `CHANGELOG.md`**

  Use Keep a Changelog format, with one `## [0.1.0] - <release date>`
  section:
  - **Added:**
    - the salt-lint rules, with their IDs;
    - `.salt-lint` and `salz.toml`;
    - `# noqa`;
    - text and JSON output;
    - pre-commit;
    - Salt version checks 301/302 for 3006 and 3008;
    - `file_roots`;
    - static Linux binaries.
  - Link to `docs/rules.md` for the differences from salt-lint.

- [ ] **Step 3: Run the suite and commit**

  Run: the Global Constraints commands. Expected: all green.

  ```bash
  git commit -m "docs: changelog and 0.1.0 markers" -- CHANGELOG.md docs/rules.md README.md
  ```

---

## After the final review: publish v0.1.0

This section runs after the whole-branch review and its fix pass, not
before the review package. Every step that changes something outside this
machine is **ASK**.

1. **ASK** to merge `phase3-first-release` into `main` and push `main`.
   Expected: CI `success` on `main`.
2. **ASK** to make the repository public:
   `gh repo edit veedel-oss/salz --visibility public --accept-visibility-change-consequences`.
3. **ASK** to tag and push the release:
   `git tag -s v0.1.0 -m "salz 0.1.0" && git push origin v0.1.0`.
   Expected: Release `success`, and `gh release view v0.1.0 -R veedel-oss/salz --json assets`
   lists 4 assets: 2 tarballs and 2 `.sha256` files.
4. **Verify the README's install path.** In the scratchpad:
   - download the x86_64 tarball and its `.sha256`;
   - `sha256sum -c`, unpack, and run `./salz --version`.
   Expected: `salz 0.1.0`.
5. **Verify pre-commit.**
   - In a scratch git repository, install `pre-commit` in a venv and copy
     the README's snippet (`rev: v0.1.0`).
   - Add the downloaded `salz` to `PATH`. The hook is `language: system`.
   - Commit an `.sls` with a trailing space.
   Expected: the hook reports 201.
