# salt-lint rule inventory

Reference for salz's Phase 1 (feature parity). This document describes what the
original [salt-lint](https://github.com/warpnet/salt-lint) does, exactly, and
where salz's fixtures deliberately expect something else.

- Source: salt-lint `main` at `172f9121d82ff8452f7852877ccf34b33b50db8e` (2026-05-06)
- Latest release: 0.9.2 on PyPI (2023-02-09); differences listed [below](#092-vs-main)
- Fixtures: [`tests/fixtures/`](../tests/fixtures/README.md); validation tool:
  [`tools/upstream-check/`](../tools/upstream-check/README.md)

## Rules

32 rules. *Engine* says how a rule looks at a file (see [Engine semantics](#engine-semantics)):
**line** = per physical line, **line+raw** = per line after blanking Jinja raw
blocks, **text** = regex over the whole file, **path** = file name only.
*Files* lists the file types the rule runs on; **all** means every file passed
to the linter, whatever its extension.

| ID | Short description | Tags | Severity | Files | Engine | Detection logic (exact) | Since |
|---|---|---|---|---|---|---|---|
| 201 | Trailing whitespace | formatting | INFO | all | line | Remove every `\r` from the line, then `line.rstrip() != line` (any trailing Unicode whitespace). | v0.0.1 |
| 202 | Jinja statement should have spaces before and after: `{% statement %}` | formatting, jinja | LOW | sls, jinja | line+raw | `{%[^ \-\+]\|{%[\-\+][^ ]\|[^ \-\+]%}\|[^ ][\-\+]%}` | v0.0.2 |
| 203 | Most files should not contain tabs | formatting | LOW | sls | line | `'\t' in line` | v0.0.1 |
| 204 | Lines should be no longer than 160 chars | formatting | VERY_LOW | all | line | `len(line) > 160`; length in Unicode code points, line without its line break. Limit is not configurable. | v0.0.1 |
| 205 | Use ".sls" as a Salt State file extension | formatting | MEDIUM | all | path | `os.path.splitext(path)[1] not in ['.sls']` (case-sensitive). Reported on line 1, also for empty files. | v0.0.1 |
| 206 | Jinja variables should have spaces before and after: `{{ var_name }}` | formatting, jinja | LOW | sls, jinja | line+raw | `{{[^ {}\-\+\d]\|{{[-\+][^ {}]\|[^ {}\-\+\d]}}\|[^ {}][-\+\d]}}` (digits directly inside the braces are allowed so that `"{{0}}"`-style string literals pass). | v0.0.1 |
| 207 | File modes should always be encapsulated in quotation marks | formatting | HIGH | sls | line | `^\s+- (?:dir_\|file_)?mode: (?:(\d{3,4})(?:['"]\|\s\|$)\|(['"]\d{3,4}(?:[^\d'"]\|$)))`: unquoted 3–4 digit mode, or a quote on only one side. | v0.0.3 |
| 208 | File modes should always contain a leading zero | formatting | LOW | sls | line | `^\s+- (?:dir_\|file_)?mode: ['"]?([0-9]{3})(?:['"\s]\|$)`: exactly three digits, quoted or not. | v0.0.3 |
| 209 | Jinja comment should have spaces before and after: `{# comment #}` | formatting, jinja | LOW | sls, jinja | line+raw | `{#[^ \-\+]\|{#[\-\+][^ ]\|[^ \-\+]#}\|[^ ][\-\+]#}` | v0.0.5 |
| 210 | Numbers that start with '0' should always be encapsulated in quotation marks | formatting | HIGH | sls | line | Match `^[^:]+:\s{0,}0[0-9]{1,}\s{0,}((?={#)\|(?=#)\|(?=$))`; drop the match if the matched text contains `[ T]\d\d:\d\d(?:[: ]\|$)` (time values, since 2024-01, not in 0.9.2). | v0.0.6 |
| 211 | pillar.get or grains.get should be formatted differently | formatting, jinja | HIGH | sls, jinja | line+raw | `{{( \|\-\|\+)?.(pillar\|grains).get\[.+}}` (note the unescaped `.`). | v0.0.10 |
| 212 | Most files should not contain irregular spaces | formatting | LOW | all | line | Line contains any of U+000B, U+000C, U+00A0, U+0085, U+1680, U+180E, U+FEFF, U+2000–U+200B, U+2028, U+2029, U+202F, U+205F, U+3000. | v0.1.0 |
| 213 | SaltStack recommends using cmd.run together with onchanges, rather than cmd.wait | formatting | LOW | sls | line | `^\s{2}cmd\.wait:(\s+)?$` | v0.5.0 |
| 214 | SLS file with a period in the name (besides the suffix period) can not be referenced | formatting | HIGH | sls | path | `len(basename(path).split('.')) > 2`. Reported on line 1. | v0.5.0 |
| 216 | "onchange" looks like a typo. Did you mean "onchanges"? | formatting | LOW | sls | line | `^\s+- (on_?change(\|_in\|_any)\|on_changes(\|_in\|_any)):` | v0.6.0 |
| 217 | "requires" looks like a typo. Did you mean "require"? | formatting | LOW | sls | line | `^\s+- requires(\|_in\|_any):` | v0.6.0 |
| 219 | Nested dictionaries (in context or defaults) should be over-indented | formatting | HIGH | sls | text | Multiline regex `^(\s+)-\s+(context\|defaults):[^{[\n]*\n^\1\s{0,3}[^-{[\s]*:\s.+` over the whole file: the first key under `- context:`/`- defaults:` is indented less than 4 columns past the dash. Reported on the last line of the match (the key). | develop (in 0.9.0+) |
| 901 | Using the quiet argument with cmd.run is deprecated. Use output_loglevel: quiet | deprecation | HIGH | sls | text | Multiline regex `^.+\n^\s{2}cmd\.run:(?:\n.+)+\n^\s{4}- quiet\s?.*` (no blank line between the state and `- quiet`). Reported on the last line of the match. | v0.5.0 |
| 902 | State 'elasticsearch_index.absent' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}elasticsearch_index\.absent(?=:\|$)` | v0.5.0 |
| 903 | State 'virt.reverted' is deprecated since SaltStack version '2016.3.0' | deprecation | HIGH | sls | line | `^\s{2}virt\.reverted(?=:\|$)` | v0.5.0 |
| 904 | State 'virt.saved' is deprecated since SaltStack version '2016.3.0' | deprecation | HIGH | sls | line | `^\s{2}virt\.saved(?=:\|$)` | v0.5.0 |
| 905 | State 'virt.unpowered' is deprecated since SaltStack version '2016.3.0' | deprecation | HIGH | sls | line | `^\s{2}virt\.unpowered(?=:\|$)` | v0.5.0 |
| 906 | State 'docker.absent' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}docker\.absent(?=:\|$)` | v0.5.0 |
| 907 | State 'docker.image_absent' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}docker\.image_absent(?=:\|$)` | v0.5.0 |
| 908 | State 'docker.image_present' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}docker\.image_present(?=:\|$)` | v0.5.0 |
| 909 | State 'docker.mod_watch' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}docker\.mod_watch(?=:\|$)` | v0.5.0 |
| 910 | State 'docker.network_absent' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}docker\.network_absent(?=:\|$)` | v0.5.0 |
| 911 | State 'docker.network_present' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}docker\.network_present(?=:\|$)` | v0.5.0 |
| 912 | State 'docker.running' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}docker\.running(?=:\|$)` | v0.5.0 |
| 913 | State 'docker.stopped' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}docker\.stopped(?=:\|$)` | v0.5.0 |
| 914 | State 'docker.volume_absent' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}docker\.volume_absent(?=:\|$)` | v0.5.0 |
| 915 | State 'docker.volume_present' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls | line | `^\s{2}docker\.volume_present(?=:\|$)` | v0.5.0 |

**Long descriptions.** Each rule also has a `description`, which `-L` and `-v` output
print after the short one. It equals the short description, except for:

| ID | Description |
|---|---|
| 201 | There should not be any trailing whitespace |
| 203 | Tabs can cause unexpected display issues, use spaces |
| 204 | Long lines make code harder to read and code review more difficult |
| 205 | Salt State files should have the ".sls" extension |
| 211 | pillar.get and grains.get should always be formatted like salt['pillar.get']('item'), grains['item1'] or  pillar.get('item') |
| 212 | Irregular spaces can cause unexpected display issues, use spaces |

Severity levels used: INFO, VERY_LOW, LOW, MEDIUM, HIGH. Regexes are Python
`re` syntax and use `search` (unanchored unless the pattern starts with `^`).
The `(\|…)` alternations are escaped table pipes: read them as `|`.

### Removed rule IDs

These IDs existed once and must not be reused for something else:

| ID | Rule | Removed |
|---|---|---|
| 215 | `FileManagedReplaceContentRule`: "Using 'replace: False' is required when not specifying content" | before release 0.5.0 (`c1c28a9`, 2021-01-17) |
| 218 | `TypoContentsRule`: '"content" looks like a typo. Did you mean "contents"?' | 2021-06-01 (`bbab6f2`) |
| 801 | `CronStateHasIdentifierRule`: "It is recommended to use an identifier with cron.present" | before release 0.5.0 (`c1c28a9`) |

## salz-only rules

These rules have no salt-lint counterpart (their fixtures are reported as
`salz-only` by `tools/upstream-check`). They run only when a Salt version is
configured (`salt_version` in `salz.toml`, or `--salt-version`).

| ID | Short description | Tags | Severity | Files | Engine | Detection logic | Since |
|---|---|---|---|---|---|---|---|
| 301 | State module not available in this Salt version | version | HIGH | sls | states | The state's module is not in the configured version's data, not provided by a declared extension, not a custom `_states` module, **and** salz knows it from another supported version or from `extensions.toml`. Unknown modules are not reported. | salz 0.1.0 |
| 302 | Unknown function of a state module | version | HIGH | sls | states | The module is a Salt core module of the configured version (not overridden by a declared extension or custom module) and the function is not in its list. Suggests the one function within edit distance 2 closer than all others. | salz 0.1.0 |

**states** engine: the file is rendered and parsed, then every state
declaration is checked:

- Rendering: shebang `#!jinja|yaml` (or none) renders Jinja, `#!yaml` parses
  directly, any other renderer skips the file. Salt's tags `import_yaml`,
  `import_json`, `import_text`, `load_yaml`, `load_json`, `load_text` and
  `profile` are rewritten into plain Jinja (line count unchanged). `pillar`
  and `opts` are empty; `grains` holds only `saltversion` and
  `saltversioninfo` of the configured version (`"3008.6"`, `[3008, 6]`);
  `.get(key, default)` and
  `salt['pillar.get'|'grains.get'|'config.get'|'config.option'|'defaults.get']`
  return the default (for the `salt[...]` functions `''` when none is given,
  as in Salt; `.get` on `pillar`/`grains` gives none, as `dict.get`); other `salt[...]` calls return undefined; undefined
  values chain (`grains.os.family` is undefined, not an error), also
  through methods (`undefined.items()` is undefined, `undefined.get(k, d)` is
  `d`). Python's `dict`/`list`/`str` methods work; the mutating `update`,
  `append`, `extend` and `insert` do nothing and `setdefault` returns the
  existing value or the default, because minijinja values are immutable;
  `str.format` formats undefined positional arguments as empty text
  (undefined keyword arguments fail the render). Salt's Jinja
  filters pass their input through, its tests are false, its globals are
  undefined, except `load_yaml`, `load_json`, `yaml`, `json` (options such
  as `yaml(False)` or `json(sort_keys=False)` accepted), `traverse` (a
  `:`-delimited path into mappings and lists, else the default; unlike Salt
  it does not search mappings inside a list for a key that is not a number)
  and `odict`;
  the stand-ins take keyword arguments and at most three positional
  arguments after the input (a fourth fails the render). `salt[x]` with a key that is not a
  string (often undefined) is also a callable returning undefined. Jinja's
  `default` filter takes its keywords (`default(x, boolean=True)`) and the
  `callable` test is true for functions and `salt[...]` entries.
  Templates load from the `file_roots` directories, in order (default: the
  configuration file's directory), and only from inside them; missing ones
  are empty. A symlink in a root that leads outside it is not followed
  (Salt follows it, `fileserver_followsymlinks`). A linted file is named (`sls`, `tpldir`, `./` imports) after
  its path in the first file root that contains it, else in the
  configuration file's directory. A render needing more than 10
  million instructions or 64 levels of nesting (imports included) is
  abandoned. Imported files are rendered in the importing file's render and
  see its variables.
- States: top-level keys other than `include`, `exclude` and `extend` are
  state IDs (`extend` is searched one level down); inside an ID, every key
  not starting with `__` is `module.function`, or `module` with the function
  as the first plain string in its list.
- Line: from the line declaring the state ID (`id:`, `'id':`, `"id":`; else
  from the top), the first `module.function` line, else the short form's
  `module:` line (for 302 its `- function` line), else the ID line, else
  line 1. `# noqa` applies to that line; one finding per line and rule.
- Top files (`top.sls`, or a name ending in `_top.sls` or `-top.sls`) get no
  301/302 checks: they map targets to SLS names, which would read as
  short-form states.
- Pillar files are linted like state files when they are in the linted
  paths: their nesting can read as states and give wrong 301/302 findings.
  Known limit; exclude the pillar tree.
- A file that cannot be rendered produces no 301/302 finding and no error;
  `-v` prints the reason. The other rules are unaffected.

## Engine semantics

These apply to all rules and are what the `_features` fixtures pin down.

**Reading files.** Files are read as UTF-8 in Python text mode, so `\r\n` and
a lone `\r` both become `\n` before any rule runs. A BOM is *not* stripped
(it is U+FEFF, so rule 212 fires on line 1). A file that cannot be read is
skipped with a warning on stderr.

**File type.** Decided by lower-cased extension: `.sls` → sls; `.jinja`,
`.jinja2`, `.j2` → jinja; anything else → no type. A rule with a language
list only runs on files of those types; rules 201, 204, 205 and 212 have no
list and run on every file (so a `.txt` passed explicitly gets 201/204/205/212).

**Line rules** (`line`): the text is split on `\n`. A line whose first
non-blank character is `#` is skipped entirely. A rule reports at most one
finding per line, however often the pattern occurs on it.

**Jinja raw blocks** (`line+raw`, rules 202, 206, 209, 211): before line
matching, `{%[+-]?\s?raw\s?[+-]?%}.*{%[+-]?\s?endraw\s?[+-]?%}` (DOTALL, greedy)
is replaced by as many line breaks as it spans, so line numbers stay put.

**Text rules** (219, 901): `re.finditer` over the whole text; the finding is
reported on the line of the match's last character.

**Path rules** (205, 214): one finding on line 1, based on the file name.

**`# noqa`.** For a line rule, if the line contains `# noqa`, the text after
it is split on whitespace and the rule is skipped when its ID is one of the
tokens (`# noqa: 204 206` and `# noqa 204` work; `# noqa:204` and bare
`# noqa` do nothing). For text rules (219, 901) the same check runs over
every line of the matched section. Path rules (205, 214) cannot be
suppressed with noqa.

**Rule selection** (per file, per rule):
1. `tags` (CLI `-t`, config `tags`): if non-empty, the rule runs only if its
   ID or one of its tags is in the set. Values are compared as given, so an
   unquoted YAML integer never matches an ID.
2. `rules.<id-or-tag>.ignore` (config only): newline-separated gitwildmatch
   patterns matched against the file path *as passed on the command line*;
   a match for the rule's ID or any of its tags skips the rule for that file.
3. `skip_list` (CLI `-x`, config `skip_list`): IDs or tags; each entry is
   `str()`-converted and split on commas. A match skips the rule.

**Inputs.**
- File arguments are linted as given (any extension).
- A directory argument lints only `<dir>/init.sls`, nothing recursive.
- Whenever stdin is not a TTY, it is read and linted as a temporary `.sls` file.
- `exclude_paths` (CLI `--exclude`, config) drops a file if its path *as passed*
  starts with any entry, or with the entry's absolute path (plain string prefix,
  no glob).

**Configuration.** `.salt-lint` (YAML) is looked up from the working directory
upwards, stopping at a directory that contains `.git`; `-c <file>` overrides it.
Keys: `verbosity` (int, added to `-v`), `exclude_paths`, `skip_list`, `tags`,
`use_default_rules`, `rulesdir`, `json`, `severity`, `codeclimate`,
`rules: {<id-or-tag>: {ignore: <string>}}`. CLI list values and config list
values are concatenated. Invalid YAML or a non-string `ignore` is a config error.

**Output.** Findings are sorted by (file name, line, rule ID). Formats:
default text, `--severity` (text plus severity), `--json` (array of
`{id, message, filename, linenumber, line, severity}`; prints nothing when
there are no findings), `--codeclimate` (GitLab Code Quality; cannot be
combined with `--json`/`--severity`; added after 0.9.2). Other flags:
`-L` list rules, `-T` list tags, `-r`/`-R` custom rule dirs, `--nocolor`,
`--force-color`, `-v`.

**Exit codes.** `0` no findings (also after `-L`/`-T`); `2` findings, *or* a
configuration error; `1` no input files and no listing flag (usage shown).

## 0.9.2 vs main

Commits since the 0.9.2 tag (`v0.9.2..172f912`) that change behaviour:

| Commit | Change | Effect on fixtures |
|---|---|---|
| `2f12381` (2024-01-03) | Rule 210 ignores time values (`[ T]\d\d:\d\d`) | `210/pass/upstream_good_number_state.sls` (`oncalendar=Sun 18:00`) is flagged by 0.9.2 |
| `fc5151a` (2024-01-07) | `.salt-lint` is looked up in parent directories (stops at `.git`) | none (fixtures pass `-c`) |
| `172f912` (2026-05-06) | `--codeclimate` output format | none |

The others are packaging, Python versions and docs. The parity target is `main`.

## Validation against salt-lint

Run with `tools/upstream-check/check.py` against a local install of the
commit above (`pip install <checkout>` in an isolated venv, Python 3.14). The
result has no mismatches and no stale divergences: every difference is one
of the declared divergences listed below.

| Case | Files | Agree | Declared divergence | Mismatch | Stale |
|---|---:|---:|---:|---:|---:|
| `201` | 6 | 6 | 0 | 0 | 0 |
| `202` | 8 | 7 | 1 | 0 | 0 |
| `203` | 5 | 5 | 0 | 0 | 0 |
| `204` | 8 | 8 | 0 | 0 | 0 |
| `205` | 8 | 5 | 3 | 0 | 0 |
| `206` | 15 | 14 | 1 | 0 | 0 |
| `207` | 7 | 7 | 0 | 0 | 0 |
| `208` | 5 | 5 | 0 | 0 | 0 |
| `209` | 4 | 4 | 0 | 0 | 0 |
| `210` | 4 | 4 | 0 | 0 | 0 |
| `211` | 6 | 3 | 3 | 0 | 0 |
| `212` | 27 | 27 | 0 | 0 | 0 |
| `213` | 6 | 4 | 2 | 0 | 0 |
| `214` | 8 | 8 | 0 | 0 | 0 |
| `216` | 3 | 3 | 0 | 0 | 0 |
| `217` | 3 | 3 | 0 | 0 | 0 |
| `219` | 6 | 4 | 2 | 0 | 0 |
| `901` | 3 | 1 | 2 | 0 | 0 |
| `902` | 5 | 4 | 1 | 0 | 0 |
| `903` | 5 | 4 | 1 | 0 | 0 |
| `904` | 5 | 4 | 1 | 0 | 0 |
| `905` | 5 | 4 | 1 | 0 | 0 |
| `906` | 7 | 6 | 1 | 0 | 0 |
| `907` | 5 | 4 | 1 | 0 | 0 |
| `908` | 5 | 4 | 1 | 0 | 0 |
| `909` | 5 | 4 | 1 | 0 | 0 |
| `910` | 5 | 4 | 1 | 0 | 0 |
| `911` | 5 | 4 | 1 | 0 | 0 |
| `912` | 5 | 4 | 1 | 0 | 0 |
| `913` | 5 | 4 | 1 | 0 | 0 |
| `914` | 5 | 4 | 1 | 0 | 0 |
| `915` | 5 | 4 | 1 | 0 | 0 |
| `_features/comment_lines` | 1 | 1 | 0 | 0 | 0 |
| `_features/exclude_paths` | 3 | 3 | 0 | 0 | 0 |
| `_features/noqa_bare` | 1 | 0 | 1 | 0 | 0 |
| `_features/noqa_no_space_after_colon` | 1 | 0 | 1 | 0 | 0 |
| `_features/noqa_rule_ids` | 1 | 1 | 0 | 0 | 0 |
| `_features/rule_ignore` | 4 | 4 | 0 | 0 | 0 |
| `_features/skip_list_comma` | 1 | 1 | 0 | 0 | 0 |
| `_features/skip_list_id` | 1 | 1 | 0 | 0 | 0 |
| `_features/skip_list_tag` | 1 | 1 | 0 | 0 | 0 |
| `_features/tags_numeric_id` | 1 | 0 | 1 | 0 | 0 |
| `_features/tags_select_id` | 1 | 1 | 0 | 0 | 0 |
| `_features/tags_select_tag` | 1 | 1 | 0 | 0 | 0 |
| `_features/upstream_config` | 7 | 6 | 1 | 0 | 0 |
| `_features/upstream_noqa` | 2 | 2 | 0 | 0 | 0 |

### Discrepancies (declared divergences)

In each of these cases the fixture expects what salz should do, and salt-lint does something else.
Every entry below was confirmed by running salt-lint.

Four of them are deliberate behaviour changes rather than plain bug fixes. They
were approved for salz on 2026-12-14: 205 does not fire on Jinja files, bare
`# noqa`, `# noqa:<id>` without a space, and unquoted numeric IDs in `tags`.

| Where | salt-lint | Fixture expects | Why salt-lint does it |
|---|---|---|---|
| `202/fail/between_raw_blocks.sls`, `206/fail/between_raw_blocks.sls` | no finding | finding on the line between two raw blocks | The raw-block regex is greedy (`.*` with DOTALL), so it blanks everything from the first `{% raw %}` to the *last* `{% endraw %}`. |
| `205/pass/macros.jinja`, `template.j2`, `template.jinja2`, `_features/upstream_config/test.jinja` | 205 on line 1 | nothing | 205 runs on every file type, so Jinja templates get told to use `.sls`. |
| `211/fail/no_space.sls` | no finding | finding | `{{( \|\-\|\+)?.(pillar…` needs exactly one arbitrary character before `pillar`; `{{pillar.get[` has none. |
| `211/fail/in_statement.sls` | no finding | finding | The regex only looks inside `{{ … }}`; `{% set x = pillar.get['x'] %}` has the same mistake. |
| `211/fail/salt_pillar_get.sls` | no finding | finding | The single arbitrary character before `pillar` cannot cover `salt.`, so `{{ salt.pillar.get['x'] }}` is missed. |
| `213/fail/four_space_indent.sls`, `901/fail/four_space_indent.sls`, `902`–`915/fail/four_space_indent.sls` | no finding | finding | The state function must be indented by exactly two spaces (`^\s{2}`); four-space style states are never matched. |
| `213/fail/bare_function.sls` | no finding | finding | `cmd.wait` without a trailing colon (no arguments) is not matched. |
| `219/fail/hyphenated_key.sls` | no finding | finding | The key class `[^-{[\s]*` excludes `-` anywhere in the key, so `custom-var:` never reaches its colon. |
| `219/fail/valueless_nested_key.sls` | line 7 | line 6 | In `:\s.+` the `\s` can match the line break after `nested:`, so the match ends on the child line `key: value` and is reported there. |
| `901/fail/upstream_bad_quiet_state.sls` (third finding) | line 27 | line 26 | In `- quiet\s?.*` the `\s?` can match the line break, so the match ends on the next line (`{% endif %}`). Upstream's own test does not assert this line number. |
| `_features/noqa_bare` | finding | nothing | Bare `# noqa` is not supported by salt-lint; the project brief requires per-line noqa. |
| `_features/noqa_no_space_after_colon` | finding | nothing | `# noqa:206` produces the token `:206`, which matches no ID. |
| `_features/tags_numeric_id` | no finding (no rule selected) | 206 finding | `tags: [206]` is an integer and is compared against the string ID `'206'`. |

## Open questions

Where salt-lint's behaviour is debatable, the fixtures for now follow
salt-lint. Each point below is a candidate for a deliberate change, which
would then become a declared divergence:

1. **Comment lines are skipped by every line rule** (`_features/comment_lines`).
   That includes the physical-format rules 201/203/204/212, so trailing
   whitespace, tabs or overlong lines in comments go unreported. Jinja in a
   YAML comment (`# {{var}}`) is still rendered by Salt, but 202/206/209/211
   skip it too.
2. **Path rules ignore `# noqa`**: 205 and 214 can only be disabled through the
   config (`skip_list`, `rules.<id>.ignore`).
3. **Rule 204's limit (160) is fixed.** ansible-lint/yamllint make it configurable.
4. **Rules 207/208 and `network.managed`**: `- mode: 802.3ad` passes only because
   `802` is followed by `.`. A bond mode like `- mode: 4` is not matched either
   (one digit), but a structural check is only possible from Phase 2 on.
5. **One finding per line**: two bad Jinja expressions on one line give a single
   202/206 finding (`202/fail/two_on_one_line.sls`). Ruff-style tooling would
   report each occurrence with a column.
6. **Directory arguments** lint only `init.sls`. salz will probably want recursive
   discovery; that is CLI behaviour and not covered by fixtures.
