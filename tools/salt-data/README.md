# salt-data

Generates the Salt data that salz embeds for its version checks (rules 301
and 302). The output is committed under `crates/salz_salt/data/`; salz never
fetches Salt or runs Python at lint time.

| File | Made by | Content |
|---|---|---|
| `salt-3006.json`, `salt-3008.json` | `generate.py` | State modules and their functions; Jinja filters, tests and globals Salt registers. |
| `extensions.toml` | `scan_extensions.py` (draft), then reviewed by hand | State modules each Salt extension provides; modules removed from core without a maintained successor. |

## Regenerate

```sh
python3 tools/salt-data/generate.py --tag v3006.31 --out crates/salz_salt/data/salt-3006.json
python3 tools/salt-data/generate.py --tag v3008.6  --out crates/salz_salt/data/salt-3008.json
python3 tools/salt-data/scan_extensions.py --out crates/salz_salt/data/extensions.toml   # needs gh
python3 tools/salt-data/check.py
```

Use the latest patch release of each supported line, and update the tags here
and in salz's tests (`data_tags_are_pinned`) when they change.

`generate.py` reads Salt with Python's `ast` module:

- module name: top-level `__virtualname__` string, else the file stem;
  files sharing a name (`x509.py`, `x509_v2.py`) are merged;
- functions: top-level `def`s (also inside top-level `if`/`try`) and
  `name = ….alias_function(fn, "name")` assignments, not starting with `_`,
  renamed by `__func_alias__`, restricted by `__load__`;
- Jinja names: `@jinja_filter`, `@jinja_test`, `@jinja_global` across `salt/`,
  plus `env.filters[...]`, `env.tests[...]`, `env.globals[...]` assignments in
  `salt/utils/templates.py`.

## Extension list

Researched on 2026-12-15 from the `salt-extensions` GitHub organisation plus
`saltstack/salt-ext-modules-vmware`. Notes:

- Table names are package names normalised as pip does (PEP 503), e.g.
  `saltext-dockermod` (the Docker states; there is no `saltext-docker`).
- `salt-extensions/community-extensions-holding` archives nearly every
  removed module but is not a maintained, installable extension, so modules
  found only there are listed under `[removed]`.
- Successors that renamed their modules (`azurearm_*` → `azurerm_*` in
  saltext-azurerm, `boto_*` → `boto3_*` in saltext-boto3) are not linked;
  the old names are under `[removed]`.

`check.py` fails if a module present in 3006 and missing in 3008 is not in
any table, or if a module is listed twice.

## Tests

```sh
python3 -m unittest discover -s tools/salt-data
```
