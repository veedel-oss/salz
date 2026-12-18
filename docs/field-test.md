# Field test: salz on public Salt formulas

salz's version checks (rules 301 and 302) were run on eight public formulas
from [saltstack-formulas](https://github.com/saltstack-formulas), for
Salt 3006 and 3008, before the 0.1.0 release. The aim: no wrong finding on
real-world code, and as many files rendered as possible.

- Date: 2026-12-15
- salz: commit `2f8c0b6` (branch `phase3-first-release`)
- How to repeat: [`tools/field-test`](../tools/field-test/README.md)

## Results

The numbers are the same for Salt 3006 and 3008.

"Rendered" counts the files whose states were checked, plus the top files,
which are skipped on purpose (salt-formula has three).

| Formula | Commit | SLS files | Rendered | 301 | 302 |
|---|---|---:|---:|---:|---:|
| nginx-formula | `e4a1df9` | 33 | 30 | 0 | 0 |
| salt-formula | `fceb252` | 45 | 45 | 0 | 0 |
| users-formula | `ed4c1f0` | 11 | 11 | 0 | 0 |
| openssh-formula | `11aec72` | 13 | 11 | 0 | 0 |
| docker-formula | `24ecc4b` | 81 | 81 | 0 | 0 |
| postgres-formula | `fdaa71f` | 17 | 14 | 0 | 0 |
| apache-formula | `1553a9d` | 61 | 61 | 0 | 0 |
| sysctl-formula | `b84fa09` | 5 | 5 | 0 | 0 |
| **Total** | | **266** | **258** | **0** | **0** |

## What the field test changed

The first run found two wrong findings and rendered 204 of 266 files.
Every problem was fixed with a test before the run above:

- **Wrong 302 in top files.** salt-formula's `dev/state_top.sls` and
  `dev/pillar_top.sls` (copied to `top.sls`) map targets to SLS names, which
  read like short-form states (`'salt': [salt.master]`). Top files
  (`top.sls`, `*_top.sls`, `*-top.sls`) are no longer checked by 301/302.
- **Jinja that salz's stand-ins did not accept.**
  - `yaml(False)` and `json(sort_keys=False)` now take their options.
  - Jinja's `default(x, boolean=True)` is supported.
  - The `callable` test exists.
  - Salt's own filters, tests and globals accept keyword arguments.
  - `salt[...]` getters default to `''` as in Salt.
  - `salt[x]` with an undefined key is callable.
  - `traverse` follows its path.
  - `str.format` with undefined arguments works.

## Correct findings

None: these formulas declare their states for the modules Salt 3008 moved
out (Docker, for example) inside loops over pillar data. salz renders with
empty pillar data, so those states are not seen. This is a known limit and
a false negative, never a wrong finding. docker-formula in particular uses
`docker_container`, `docker_image` and `docker_network`, which need
`saltext-dockermod` on Salt 3008, and salz cannot warn about them yet.

## Files that do not render (known limits)

| Reason | Files | Where |
|---|---:|---|
| `{% do x if y %}`: minijinja requires a call after `do` | 3 | nginx |
| Arithmetic on data salz does not have (`opts['config_dir'] + '/roster'`, `[a] + missing`) | 3 | openssh, postgres |
| Iterating over data salz does not have as key/value pairs | 1 | postgres |
| `#!py` renderer | 1 | openssh |

These files are skipped by 301/302 only; `salz check -v` names the reason.
