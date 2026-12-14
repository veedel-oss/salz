# Phase 1 – Feature parity with salt-lint (design)

## Intent

A Rust linter that does everything salt-lint does for SaltStack states, with
the same rule IDs, and does it correctly. "Correct" is defined by the Phase 0
fixtures (`tests/fixtures/`, see `docs/rules.md`), including the declared
divergences. UX reference: Ruff (speed, clear messages, predictable CLI) and
ansible-lint (feature scope).

## Goals

- All 32 rules (201–214, 216, 217, 219, 901–915) pass every fixture.
- Reads `.salt-lint` for compatibility; native `salz.toml`.
- `# noqa` per line (bare) and per rule.
- CLI with subcommands (Ruff style), paths/globs/stdin, rule selection by ID or tag,
  text and JSON output, defined exit codes.
- pre-commit hook, GitHub Actions CI (fmt, clippy, test), release builds for
  Linux x86_64 and aarch64, README with installation, usage, configuration and
  rule overview.

## Non-goals (Phase 1)

- Jinja rendering, YAML structure, version-aware checks (Phase 2).
- Changing any "Open question" behaviour from `docs/rules.md` (comment lines
  skipped, path rules ignore noqa, fixed 160 limit, one finding per line, …):
  Phase 1 keeps salt-lint's behaviour there.
- Custom rule directories (`-r`/`-R`, `rulesdir`): no plugin system (brief).
- CodeClimate output (not in the brief; easy follow-up).

## Anti-goals

- A fixture adjusted to make an implementation pass. When salz and a fixture
  disagree, the fixture wins unless it is demonstrably wrong; then the fix is
  its own commit with the reason.
- Slower than salt-lint on large trees.

## Decisions (approved by the user)

- Exit codes, Ruff style: `0` no findings, `1` findings, `2` error
  (config, I/O, usage, unreadable file).
- CLI with subcommands, like Ruff.
- stdin like Ruff: only with path `-` or `--stdin-filename <path>`; never
  read stdin implicitly.
- Three crates: `salz` (binary), `salz_linter` (engine + rules), `salz_workspace`
  (configuration, discovery, selection).

## Approaches considered (regex engine)

1. **`regex` crate + hand-written matchers (chosen).** Linear-time, no
   catastrophic backtracking. salt-lint's patterns that need lookaround or
   backreferences (210, 219, 902–915) are rewritten as small Rust checks.
   Several of those rules are being fixed anyway (four-space indentation, 211).
2. `fancy-regex`, porting patterns verbatim: fastest port, but it ports the
   bugs too, and backtracking can blow up on hostile input.
3. A YAML/Jinja-aware engine now: that is Phase 2. Doing it here would delay
   parity.

## Architecture

```
crates/
  salz/            bin: clap CLI, output formatting, exit codes, integration tests
  salz_workspace/  lib: config files (.salt-lint, salz.toml), discovery, file collection, rule selection
  salz_linter/     lib: Rule trait + registry, engine, noqa, Finding; pure (no I/O)
```

Dependency direction: `salz` → `salz_workspace` → `salz_linter`.

### salz_linter

- `Rule` metadata: `id: &'static str` ("201"), `short`, `description`,
  `tags: &'static [Tag]`, `severity: Severity` (Info, VeryLow, Low, Medium, High),
  `file_types: FileTypes` (Sls, Jinja, or All), `kind` (Line, LineRaw, Text, Path).
- `FileType` from the extension, compared case-insensitively: `.sls` → Sls;
  `.jinja`, `.jinja2`, `.j2` → Jinja; otherwise Other.
- Source preparation: decode UTF-8. Normalise `\r\n` and a lone `\r` to `\n`,
  like Python's universal newlines. Keep a BOM. Split into lines.
- Line rules get each line except comment lines (first non-blank char `#`) and
  return at most one finding per line. LineRaw rules see the text with every
  `{% raw %}…{% endraw %}` block (non-greedy, each block separately) replaced by
  the same number of empty lines. Text rules return findings with a line span.
  Path rules look at the path only and report on line 1.
- noqa, applied centrally after the rules run: the text after `# noqa` (an
  optional `:` is stripped from the first token) is split on whitespace and
  commas. No tokens means every rule is suppressed on that line; otherwise the
  listed IDs are. A Text finding is suppressed if any line in its span carries a
  matching noqa. Path findings cannot be suppressed (upstream behaviour, Open
  question 2).
- `Finding { rule: &'static str, line: usize, message, source_line }`.
- Public API: `lint(path: &Path, source: &str, rules: &RuleSet) -> Vec<Finding>`.
  `RuleSet` is the set of rules enabled for this file.

### salz_workspace

- Discovery: from the working directory upwards, the first directory that
  contains `salz.toml` or `.salt-lint` wins; the search stops at a directory
  containing `.git`. If a directory has both files, `salz.toml` wins and a
  warning is printed. `--config <file>` overrides discovery; `--isolated`
  ignores all config.
- `salz.toml` (snake_case keys, matching `.salt-lint` and the brief's
  `salt_version`):

  ```toml
  exclude = ["vendor/", "legacy/**/*.sls"]   # gitignore-style patterns
  select  = ["formatting", "906"]            # rule IDs or tags; default: all rules
  ignore  = ["204"]                          # rule IDs or tags
  [per_file_ignores]
  "legacy/*.sls" = ["206", "jinja"]
  ```

  Unknown keys are an error (exit 2), with a message that names the key.
- `.salt-lint` mapping: `tags` → select, `skip_list` → ignore (entries
  `str()`-converted and split on commas; integers allowed in both),
  `exclude_paths` → exclude, `rules.<id|tag>.ignore` → per_file_ignores,
  `verbosity` → verbosity. `json`, `severity` and `codeclimate` are accepted and
  ignored with a warning; `rulesdir` and `use_default_rules` give an error that
  explains there is no plugin system. YAML via `serde-saphyr`.
- Patterns (exclude, per-file ignores) use gitignore-style syntax (`globset`) and
  are matched against the path relative to the config file's directory. A
  pattern without a slash matches at any depth; a trailing `/` matches a
  directory and everything below it.
- Selection for a file: enabled if (select is empty, or the ID or a tag is
  selected), and neither the ID nor a tag is in ignore or in a matching per-file
  ignore. A CLI `--select` replaces the config's select; a CLI `--ignore`
  extends the config's ignore (Ruff semantics).
- File collection: file arguments are linted as given, whatever their
  extension. Directory arguments are walked recursively with the `ignore`
  crate, which respects `.gitignore`, skips hidden files, and collects `*.sls`,
  `*.jinja`, `*.jinja2` and `*.j2`. Glob arguments (`'states/**/*.sls'`) are
  expanded by salz. Excludes apply to every file, including files named
  explicitly. pre-commit passes explicit file names, and salt-lint behaves the
  same way; Ruff needs `--force-exclude` for this. Files are linted in parallel
  (rayon). Output is sorted by path, line, rule ID. A finding reports its path
  exactly as given on the command line, or for discovered files as the
  directory argument joined with the relative path (never canonicalised).
  stdin input is reported as the `--stdin-filename` value, otherwise `-`.

### salz (CLI, clap)

```
salz check [PATH|GLOB|-]...   lint (default: current directory)
    --select <ID|TAG,...>     (alias -t)     replaces the config select
    --ignore <ID|TAG,...>     (alias -x)     extends the config ignore
    --exclude <PATTERN>       extends exclude
    --output-format text|json (default text)
    --stdin-filename <PATH>   name for stdin input (file type, 205/214, ignores)
    --config <FILE> | --isolated
    -v/--verbose, -q/--quiet, --no-color
salz rule <ID> | --all        rule documentation (replaces salt-lint -L)
salz tag                      tags with their rules (replaces salt-lint -T)
salz --version
```

- Text output: `path:line: ID [SEVERITY] short description` per finding, then
  `Found N problems.` or nothing on success. Colours only on a TTY, honouring
  `NO_COLOR`.
- JSON output: an array that keeps salt-lint's keys for existing integrations
  (`id`, `message`, `filename`, `linenumber`, `line`, `severity`). Prints `[]`
  when there are no findings.
- Errors (bad config, unreadable or non-UTF-8 file, bad glob): a message on
  stderr, the other files are still linted, exit code 2.

## Rule notes (where the port is not a verbatim regex)

The fixtures are the specification; these notes say how to meet them.

- **State-function position** (213, 901, 902–915). Under an unindented
  `key:` line (the state ID), the first indented line sets the function
  indentation of that block. Every line at exactly that indentation that reads
  `<module>.<function>` followed by `:` or the end of the line is a state
  function. Blank, comment and Jinja-only (`{%…%}`, `{#…#}`) lines are skipped.
  This covers two- and four-space styles, several functions under one ID, and
  the colon-less short form (`  cmd.wait`). It excludes nested keys, e.g. under
  `- context:` (`nested_key.sls` fixtures).
- **901**: from a `cmd.run` state function, scan the following lines while they
  are indented deeper than the function line. Skip comment and Jinja-only lines;
  a blank line ends the block. Report every line matching `^\s+- quiet` followed by
  whitespace, `:` or the end of the line. The finding is on the `- quiet` line.
- **219**: a line `^(\s+)-\s+(context|defaults):` with nothing after the colon
  except non-`{`/`[` characters, immediately followed by a `key: value` line
  whose indentation is 0–3 columns deeper than the dash's indentation. The
  finding is on the key line.
- **210**: the same semantics as `^[^:]+:\s*0[0-9]+\s*(?={#|#|$)`, with the lookahead
  written as an optional trailing-comment group. Drop the match if the matched
  text contains `[ T]\d\d:\d\d(?:[: ]|$)`.
- **211**: a line containing `{{` or `{%` with `(pillar|grains)\.get\[` that is
  not preceded by a word character.
- 202, 206, 207, 208, 209, 216, 217: salt-lint's regexes (`docs/rules.md`) work
  unchanged with the `regex` crate. 207/208 were written with `re.VERBOSE`;
  use the compact forms from `docs/rules.md`.

## Testing

- Fixture harness: `crates/salz/tests/fixtures.rs`, with `libtest-mimic` so each
  fixture directory is its own test. It runs the built binary with cwd = the case
  directory and every file passed explicitly. Rule directories run as
  `salz check --isolated --select <id> --output-format json <files>`; feature
  cases use `--config .salt-lint` when present, otherwise `--isolated`. Findings
  are compared as `(file, line, rule)` sets. `upstream_diverges` is ignored here.
- Unit tests per rule in `salz_linter`, written test-first; workspace tests for
  config parsing, mapping, discovery and selection; CLI tests for exit codes,
  stdin, globs and errors.
- Throughout: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`.

## Delivery

- `.pre-commit-hooks.yaml`: hook `salz`, `language: rust`, `entry: salz check`,
  `files: \.(sls|jinja|jinja2|j2)$`.
- GitHub Actions: CI (fmt, clippy, test) on push and PR. On tag `v*`, release
  builds: static musl binaries for `x86_64-unknown-linux-musl` and
  `aarch64-unknown-linux-musl`, attached to the GitHub release.
- README: installation, usage, configuration (both formats, mapping table),
  rule overview (generated from the registry, with a test that checks it is up
  to date), license section (already present).

## Left to the implementer

Error message wording, colour scheme, the internal module layout inside each
crate, and the exact clap help text.
