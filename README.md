# salz

A fast linter for [SaltStack](https://saltproject.io/) state files, written in
Rust and shipped as a single static binary.

salz is an independent successor to
[salt-lint](https://github.com/warpnet/salt-lint). It uses the same rule IDs,
reads salt-lint's `.salt-lint` configuration, and fixes several of salt-lint's
false positives and misses (see [Differences from salt-lint](#differences-from-salt-lint)).

## Installation

**Release binary** (Linux x86_64 and aarch64, statically linked): download
`salz-<target>.tar.gz` from the
[releases page](https://github.com/veedel-oss/salz/releases), unpack it and put
`salz` on your `PATH`.

**From source** (needs a Rust toolchain):

```sh
cargo install --git https://github.com/veedel-oss/salz salz
```

## Usage

```sh
salz check                      # lint the current directory, recursively
salz check states/ top.sls      # directories and files
salz check 'states/**/*.sls'    # glob patterns (quoted, expanded by salz)
cat init.sls | salz check -     # standard input
salz check --select jinja,204   # only these rules (IDs or tags)
salz check --ignore 204         # skip rules
salz check --output-format json
salz check --salt-version 3008  # also check states against Salt 3008
salz rule 206                   # documentation of one rule
salz rule --all                 # all rules
salz tag                        # tags and their rules
```

Directories are searched for `*.sls`, `*.jinja`, `*.jinja2` and `*.j2` files.
Hidden files and anything matched by `.gitignore` are skipped. Files named
explicitly are linted whatever their extension.

Text output:

```
states/web.sls:12: 206 [LOW] Jinja variables should have spaces before and after: '{{ var_name }}'
Found 1 problem.
```

`--output-format json` prints an array with salt-lint's keys, so existing
integrations keep working: `id`, `message`, `filename`, `linenumber`, `line`,
`severity`.

| Option | Meaning |
|---|---|
| `-t`, `--select <IDS/TAGS>` | Run only these rules; replaces the configured selection |
| `-x`, `--ignore <IDS/TAGS>` | Skip these rules; adds to the configuration |
| `--exclude <PATTERN>` | Skip files matching gitignore-style patterns (relative to the working directory) |
| `--config <FILE>` | Use this `salz.toml` or `.salt-lint` instead of searching for one |
| `--isolated` | Ignore all configuration files |
| `--stdin-filename <PATH>` | File name for input read from stdin (file type, file-name rules, ignores) |
| `--salt-version <VERSION>` | Check states against this Salt version (`3006`, `3008`); overrides `salt_version` |
| `--output-format text\|json` | Output format (default `text`) |
| `-v`, `-q`, `--no-color` | More output, no summary line, no colours (`NO_COLOR` is honoured too) |

Standard input is only read for the path `-` or with `--stdin-filename`.

**Exit codes:** `0` no problems, `1` problems found, `2` error (invalid
configuration, unknown rule, unreadable file, path that matches nothing). On
an error, the remaining files are still linted.

### Suppressing findings

Add a `# noqa` comment to the line:

```yaml
/tmp/testfile:
  file.managed:
    - source: salt://{{unspaced_var}}/example  # noqa: 206
    - user: {{root}}  # noqa
```

`# noqa: 204 206`, `# noqa 204` and `# noqa:204` suppress the listed rules; a
bare `# noqa` suppresses every rule on that line. The file-name rules 205 and
214 cannot be suppressed this way; use `ignore` or `per_file_ignores` instead.

## Configuration

salz looks for `salz.toml` or `.salt-lint` in the working directory and its
parents, and stops at the root of the git repository. If one directory has
both, `salz.toml` wins. Patterns are gitignore-style and relative to the
directory of the configuration file.

```toml
# salz.toml
exclude = ["vendor/", "legacy/**/*.sls"]  # files to skip
select = ["formatting", "906"]            # rule IDs or tags; default: all rules
ignore = ["204"]                          # rule IDs or tags to skip
verbosity = 0
salt_version = "3008"                     # enables the version rules 301, 302
extensions = ["saltext-dockermod"]        # installed Salt extensions
file_roots = ["salt"]                     # where Salt's files live; default: ["."]

[per_file_ignores]
"legacy/*.sls" = ["206", "jinja"]
```

Unknown keys are an error.

### `.salt-lint` compatibility

An existing `.salt-lint` is read as is:

| `.salt-lint` | salz |
|---|---|
| `tags` | `select` |
| `skip_list` (entries may be comma-separated) | `ignore` |
| `exclude_paths` | `exclude` |
| `rules: {<id-or-tag>: {ignore: <patterns>}}` | `per_file_ignores` |
| `verbosity` | `verbosity` |
| `json`, `severity`, `codeclimate` | ignored with a warning; use `--output-format` |
| `rulesdir`, `use_default_rules` | error: salz has no plugin system |

Rule IDs and tags that salz does not know (for example the removed rules 215,
218 and 801) produce a warning in a `.salt-lint` and match nothing. In
`salz.toml` and on the command line they are an error.

## Salt version checks

With a Salt version set (`salt_version` in `salz.toml` or `--salt-version`),
salz also checks which state modules and functions your states use:

- **301** reports a state module the version does not have, and names the
  Salt extension that provides it. Salt 3008 moved about 230 state modules
  out of Salt core (Docker, MySQL, boto, Zabbix, …).
- **302** reports an unknown function of a Salt core state module, such as
  a typo (`file.manged`; salz suggests `managed`) or a function added or
  removed in another version.

```
states/web.sls:2: 301 [HIGH] State module not available in this Salt version: docker_container is not part of Salt 3008; it is provided by saltext-dockermod (add it to "extensions" once installed)
states/motd.sls:2: 302 [HIGH] Unknown function of a state module: file.manged is not a function of the file state module in Salt 3008; did you mean managed?
```

Supported versions are `3006` and `3008` (a patch release such as `3008.6`
is accepted and treated as `3008`). The module lists are generated from
Salt's source at `v3006.31` and `v3008.6` (see
[`tools/salt-data`](tools/salt-data/README.md)).

What counts as available:

- the state modules of Salt core in that version;
- the modules of the extensions listed under `extensions` in `salz.toml`
  (package names as on PyPI; `saltext.dockermod` and `saltext-dockermod` are
  the same);
- your own modules in `_states/*.py` anywhere in the project (the
  `__virtualname__`, or the file name), honouring `.gitignore` and `exclude`.

Modules salz knows nothing about are not reported: they may come from
another repository. Functions of extension and custom modules are not
checked.

To see the states, salz renders each SLS file's Jinja the way Salt would,
without a master: `pillar` is empty, `grains` holds only the Salt version
(`saltversion`, `saltversioninfo`), `pillar.get(key, default)`
returns the default, `salt['…']` calls return nothing, Salt's filters pass
values through, and `import_yaml`, `load_yaml`, `{% from "map.jinja" import … %}`
and `include` read files from the project. They are looked up in
`file_roots`, in order, like Salt's `file_roots` for the `base` environment
(default: the directory of the configuration file, or the working directory
when there is none); each file is named after its path in the first root that
contains it (`salt/nginx/init.sls` with `file_roots = ["salt"]` is `nginx`).
Findings point at the line in the source that declares the state. As a result:

- states inside loops over pillar or grains data are not seen (no finding,
  never a wrong one);
- `{% do x.update(…) %}`, `.append(…)`, `.extend(…)` and `.insert(…)` change
  nothing (template values are read-only here), which in practice only
  matters for pillar data, which is empty anyway;
- top files (`top.sls`, `*_top.sls`, `*-top.sls`) are not checked by these
  two rules;
- pillar files look like states to salz and can get wrong 301/302
  findings (`service: [rsyslog]` reads as `service.rsyslog`); keep them out
  with `exclude = ["pillar/"]`;
- a symlink inside a file root that points outside it is not followed
  (Salt follows it); list its target as a file root of its own;
- files with another renderer (`#!py`, `#!pyobjects`, …) and files that do
  not render are skipped by these two rules only; `-v` says why.

How the checks fare on real code: [field test on eight public
formulas](docs/field-test.md).

## pre-commit

```yaml
repos:
  - repo: https://github.com/veedel-oss/salz
    rev: v0.1.0
    hooks:
      - id: salz
```

The hook runs `salz check` on staged `.sls` and Jinja files. `salz` must be
installed and on your `PATH`.

## Rules

<!-- rules:start -->
| ID | Description | Tags | Severity | Files |
|---|---|---|---|---|
| 201 | Trailing whitespace | formatting | INFO | all |
| 202 | Jinja statement should have spaces before and after: '{% statement %}' | formatting, jinja | LOW | sls, jinja |
| 203 | Most files should not contain tabs | formatting | LOW | sls |
| 204 | Lines should be no longer than 160 chars | formatting | VERY_LOW | all |
| 205 | Use ".sls" as a Salt State file extension | formatting | MEDIUM | all |
| 206 | Jinja variables should have spaces before and after: '{{ var_name }}' | formatting, jinja | LOW | sls, jinja |
| 207 | File modes should always be encapsulated in quotation marks | formatting | HIGH | sls |
| 208 | File modes should always contain a leading zero | formatting | LOW | sls |
| 209 | Jinja comment should have spaces before and after: '{# comment #}' | formatting, jinja | LOW | sls, jinja |
| 210 | Numbers that start with '0' should always be encapsulated in quotation marks | formatting | HIGH | sls |
| 211 | pillar.get or grains.get should be formatted differently | formatting, jinja | HIGH | sls, jinja |
| 212 | Most files should not contain irregular spaces | formatting | LOW | all |
| 213 | SaltStack recommends using cmd.run together with onchanges, rather than cmd.wait | formatting | LOW | sls |
| 214 | SLS file with a period in the name (besides the suffix period) can not be referenced | formatting | HIGH | sls |
| 216 | "onchange" looks like a typo. Did you mean "onchanges"? | formatting | LOW | sls |
| 217 | "requires" looks like a typo. Did you mean "require"? | formatting | LOW | sls |
| 219 | Nested dictionaries (in context or defaults) should be over-indented | formatting | HIGH | sls |
| 301 | State module not available in this Salt version | version | HIGH | sls |
| 302 | Unknown function of a state module | version | HIGH | sls |
| 901 | Using the quiet argument with cmd.run is deprecated. Use output_loglevel: quiet | deprecation | HIGH | sls |
| 902 | State 'elasticsearch_index.absent' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
| 903 | State 'virt.reverted' is deprecated since SaltStack version '2016.3.0' | deprecation | HIGH | sls |
| 904 | State 'virt.saved' is deprecated since SaltStack version '2016.3.0' | deprecation | HIGH | sls |
| 905 | State 'virt.unpowered' is deprecated since SaltStack version '2016.3.0' | deprecation | HIGH | sls |
| 906 | State 'docker.absent' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
| 907 | State 'docker.image_absent' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
| 908 | State 'docker.image_present' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
| 909 | State 'docker.mod_watch' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
| 910 | State 'docker.network_absent' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
| 911 | State 'docker.network_present' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
| 912 | State 'docker.running' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
| 913 | State 'docker.stopped' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
| 914 | State 'docker.volume_absent' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
| 915 | State 'docker.volume_present' is deprecated since SaltStack version '2017.7.0' | deprecation | HIGH | sls |
<!-- rules:end -->

Run `salz rule <ID>` for details. The exact detection logic of every rule is
documented in [docs/rules.md](docs/rules.md).

### Differences from salt-lint

salz fixes these salt-lint problems on purpose (details and test cases in
[docs/rules.md](docs/rules.md#discrepancies-declared-divergences)):

- Code between two `{% raw %}` blocks is checked (salt-lint skips everything
  from the first `{% raw %}` to the last `{% endraw %}`).
- State rules (213, 901, 902–915) find states in any indentation style, not only
  with two spaces, and `cmd.wait` without a colon.
- 211 also finds `{{pillar.get[...]}}` without a space, `{{ salt.pillar.get[...] }}`
  and the same mistake in `{% ... %}` statements.
- 219 also finds under-indented keys containing a hyphen (`custom-var:`), and
  reports an under-indented key without a value (`nested:`) on its own line.
- 901 reports the `- quiet` line itself.
- 205 does not ask Jinja templates (`.jinja`, `.jinja2`, `.j2`) to use `.sls`.
- A bare `# noqa` suppresses all rules on the line; `# noqa:206` works without a space.
- An unquoted numeric rule ID in `tags` (`tags: [206]`) selects that rule.

Also different by design: exit code `1` (not `2`) for findings, stdin only on
request, recursive directory search, and gitignore-style patterns instead of
prefix matching for `exclude_paths`.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

Some test fixtures are derived from [salt-lint](https://github.com/warpnet/salt-lint)
(MIT); see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
