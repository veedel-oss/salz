# upstream-check

Temporary scaffolding: runs the original salt-lint against salz's fixtures
and reports, per fixture file, whether salt-lint agrees with `expected.json`.
It shows how far the fixtures match salt-lint while salz is being built. It
never changes fixtures, and nothing in salz depends on it. Delete it once the
comparison is no longer useful.

## Setup (isolated venv, outside the repository)

```sh
git clone https://github.com/warpnet/salt-lint.git /tmp/salt-lint
git -C /tmp/salt-lint checkout 172f9121d82ff8452f7852877ccf34b33b50db8e
python3 -m venv /tmp/salt-lint-venv
/tmp/salt-lint-venv/bin/pip install /tmp/salt-lint   # the checkout, not PyPI 0.9.2
```

## Run

```sh
python3 tools/upstream-check/check.py --salt-lint /tmp/salt-lint-venv/bin/salt-lint
python3 tools/upstream-check/check.py --salt-lint … --markdown   # table for docs/rules.md
```

Per file the status is one of:

| Status | Meaning | Exit code |
|---|---|---|
| `ok` | salt-lint produces exactly the expected findings | 0 |
| `declared-divergence` | salt-lint differs, and the file is listed in `upstream_diverges` | 0 |
| `MISMATCH` | salt-lint differs and nothing explains it: fix the fixture if it is wrong, otherwise declare the divergence with a reason | 1 |
| `stale-divergence` | the file is listed in `upstream_diverges`, but salt-lint agrees | 1 |
| `salz-only` | the case uses `salt_version` or a `salz.toml`, which salt-lint does not have; not run | 0 |

How it runs salt-lint: working directory = case directory, files passed by
relative path, `--json`, `-t <rule>` for rule directories, and `-c` pointing to
the case's `.salt-lint` or an empty config. salt-lint always lints stdin when
stdin is not a TTY; the checker pipes in empty input and ignores the resulting
temporary file.
