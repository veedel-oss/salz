# Phase 3: First release (v0.1.0) — design

## Intent

salz works and is tested, but only on this machine and only against fixtures
we wrote ourselves. Phase 3 makes it usable by other people, as a published
v0.1.0 with working CI, release binaries and a pre-commit hook. Before that
release, it checks the main promise of the version checks on real Salt
formulas: no wrong findings caused by guessing.

## State at the start (2026-12-15)

- `veedel-oss/salz` exists on GitHub. It is private, and `main` is pushed
  (`750c814`). There are no tags.
- The first CI run failed at startup, so neither workflow has ever run. The
  organisation allows only GitHub-owned and verified-creator actions (plus
  `astral-sh/ruff-action` and `hadolint/hadolint-action`), and every action
  must be pinned to a full commit SHA. `ci.yml` and `release.yml` break both
  rules:
  - they reference actions by tag (`@v4`, `@stable`);
  - they use `dtolnay/rust-toolchain`, `Swatinem/rust-cache` and
    `softprops/action-gh-release`, which are not allowed.
- The README's pre-commit example uses `rev: v0.1.0`, and `docs/rules.md` says
  "Since: unreleased" for rules 301 and 302.
- Two minors were deferred from the Phase 2 review: findings placed inside
  block scalars, and `_states` discovery walking excluded directories.
- Templates resolve against the configuration file's directory, so
  `map.jinja` imports do not resolve when states live in a subdirectory such
  as `salt/` (a Phase 2 ruling).

## Goals

1. CI and the release workflow run under the organisation's action policy.
2. A `file_roots` setting, so imports resolve in repositories whose Salt files
   are not at the top level.
3. The two deferred fixes.
4. A field test on public Salt formulas. Every wrong 301/302 finding it turns
   up is fixed before the release.
5. Release v0.1.0: tag, binaries, a working pre-commit hook, and accurate
   docs.

## Non-goals

- Checking the arguments of state functions.
- Function lists for extension modules.
- Publishing to crates.io. Installing from git and from release binaries
  stays the way it is; crates.io can come later.
- Windows or macOS binaries.
- Changing the organisation's action policy.

## Anti-goals

- A release whose 301/302 report wrong things on mainstream formulas.
- Workflows that pass only because the policy was loosened or an action was
  allow-listed for us.
- Code from the field-test formulas copied into this repository. Fixtures
  that come out of the field test are minimal reproductions we write
  ourselves.

## Constraints

- Everything stays green: fmt, clippy `-D warnings`, `cargo test`, and the
  salt-data checks. Commits stay small and GPG-signed.
- Nothing is pushed, tagged or made public without asking at that moment.
- Supported Salt versions stay 3006 and 3008.

## Approaches

**Workflows under the policy.**
1. Use GitHub-owned actions only (`actions/checkout`, `actions/cache`,
   `actions/upload-artifact`, `actions/download-artifact`), each pinned to a
   full SHA with its tag in a comment. Everything else runs in `run:` steps:
   `rustup` for the toolchain, `cargo install cross` for the musl builds, and
   `gh release create` for publishing. **Chosen.** It works under today's
   policy, and every tool in use is either GitHub's own or pinned by us.
2. Ask the organisation admins to allow the three third-party actions. This
   makes salz depend on a policy exception, and it is an anti-goal.
3. Self-hosted runners. Too much infrastructure for a linter.

**`file_roots`.**
1. A list of directories in `salz.toml`, searched in order the way Salt
   searches the `base` environment's `file_roots`. **Chosen.** It mirrors
   Salt's own setting, and it covers formula repositories mounted as extra
   roots next to the main states directory.
2. A single `file_root` string. Simpler, but it cannot express formulas next
   to the main states.
3. Auto-detection, for example the directory that holds `top.sls`. That is
   guessing, which goes against the anti-goal.

**Field test.**
1. A script with a pinned list of repositories, run by hand, with a summary
   kept in the repository. **Chosen.**
2. Running it in CI. Network access and upstream churn would make CI flaky,
   and the point is a careful read of every finding, which a CI job cannot
   do.

## Design

### 1. Workflows

- `ci.yml` runs fmt, clippy (`-D warnings`), `cargo test --all` and the two
  salt-data Python checks on pushes and pull requests.
  - The toolchain comes from `rustup` (stable, minimal profile, plus rustfmt
    and clippy).
  - `actions/cache` caches cargo and `target/`, keyed on `Cargo.lock`.
- `release.yml` runs on `v*` tags and on `workflow_dispatch`.
  - A manual run builds both targets and uploads them as workflow artifacts
    only. That makes it a dry run.
  - On a tag, a publish job creates the GitHub release with
    `gh release create "$GITHUB_REF_NAME" --generate-notes` and attaches both
    tarballs and their checksums.
  - Builds use `cross` (installed at a pinned version) for
    `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`, as today.
- Every `uses:` names a full 40-character SHA, with the tag it stands for in
  a comment.
- Done when CI is green on GitHub and a manual release run produces both
  tarballs, each binary statically linked.

### 2. `file_roots`

- `salz.toml`: `file_roots = ["salt", "formulas/nginx-formula"]`.
  - Paths are relative to the configuration file's directory.
  - The default is `["."]`, which is today's behaviour.
  - `.salt-lint` has no such option. The key there gets the
    unknown-key warning, as `salt_version` does.
- **Template lookup.** A name such as `nginx/map.jinja` or
  `salt://nginx/map.jinja` is looked up in each root in order, and the first
  file that exists wins.
  - Every root is confined the way the single root is today: no `..` above
    the root, and no symlink leading out of it.
  - Missing everywhere means an empty template, as today.
- **A linted file's own name** (for `sls`, `slspath`, `tpldir`, `tplfile`
  and `./` imports) is its path relative to the first root that contains it.
  A file inside no root keeps today's naming, relative to the configuration
  file's directory. This applies to `--stdin-filename` too.
- A root that does not exist produces a warning:
  `file_roots entry "x" does not exist`.
- `_states` discovery still walks the whole project. Custom modules only
  ever silence findings, so a wider search can never add a wrong one.
- There is no command-line flag. Without a configuration file the root is
  the working directory, as today.
- Docs: the README configuration section and the "Salt version checks"
  section, plus the engine semantics in `docs/rules.md`.

### 3. Deferred fixes

- **Locator.** Lines inside a YAML block scalar are never matched when
  searching for a state's line. A block scalar starts after a key or list
  item whose value is `|` or `>` (with optional indicators). It runs while
  the following lines are blank or indented deeper than that line. Done when
  the Phase 2 reviewer's example reports line 5 and `# noqa` on line 5
  applies.
- **`_states` discovery** no longer descends into excluded directories. Its
  results stay the same.

### 4. Field test

- `tools/field-test/` holds:
  - a list of repositories, each with name, URL, pinned commit, `file_roots`
    and Salt versions;
  - a script (Python, stdlib only, like `tools/salt-data`) that shallow-clones
    each repository into a scratch directory outside this repository and
    runs `salz check --output-format json` for Salt 3006 and 3008.
- Per repository the script prints:
  - the number of SLS files and the share that rendered;
  - the 301/302 findings;
  - render failures grouped by reason.
- Repositories: about eight from `saltstack-formulas` that use Jinja heavily
  and cover common state modules. A starting set is nginx, salt, users,
  openssh, docker, postgres, apache and sysctl. Each is pinned to the commit
  current at test time.
- **Every 301/302 finding is checked by hand** against the Salt source at
  the release tag.
  - A wrong finding is a bug. It is fixed test-first, with a minimal fixture
    we write ourselves (origin `salz (field test: <repo>)`).
  - Correct findings are kept as examples.
- **Render failures caused by salz's stand-ins** are fixed where the fix is
  small. The rest are listed with their reasons and counts.
- `docs/field-test.md` records the date, the pinned commits, the numbers,
  the correct findings and the known limits. The release notes link to it.
- Done when the pinned set produces no wrong 301/302 finding.

### 5. Release v0.1.0

- `docs/rules.md`: "Since" for 301 and 302 becomes `0.1.0`.
- `CHANGELOG.md` gets one entry for 0.1.0 (Keep a Changelog format).
- Steps that need your yes, each asked when it comes up:
  1. every push. The first comes right after the workflow fix, because CI
     can only be verified on GitHub;
  2. making `veedel-oss/salz` public;
  3. pushing the tag `v0.1.0`, which starts the release.
- Done when:
  - the release page has both tarballs and their checksums;
  - the README's install steps work as written (download, unpack, run
    `salz --version`);
  - a scratch repository using the README's pre-commit snippet with
    `rev: v0.1.0` runs the hook.

## Order

1. Workflows first, so every later change is checked on GitHub too.
2. Then `file_roots` and the two deferred fixes.
3. Then the field test, which runs on the finished checks.
4. The release comes last.

## Left to the builder

- The exact action SHAs, the cache keys and the `cross` version.
- The block-scalar detection algorithm, within the rule above.
- The final repository list and pins for the field test.
- The layout of the field-test script's output.
- The wording of the changelog.
