# Fixtures

Language-agnostic test cases for salz: plain input files plus one
`expected.json` per case directory. They define the **correct** behaviour;
where the original salt-lint behaves differently, the case says so explicitly.

## Layout

```
tests/fixtures/
  <rule-id>/            one directory per rule (e.g. 201, 906)
    fail/…              files that must trigger the rule
    pass/…              files that must not trigger it
    expected.json
  _features/<case>/     configuration, noqa and selection behaviour
    .salt-lint          optional config for this case
    …files…
    expected.json
```

## Running a case

- Working directory: the case directory. Every file in it (recursively)
  except `expected.json`, `.salt-lint` and `salz.toml` is linted, passed by its relative
  path (e.g. `fail/a.b.sls`). File names are part of the input (rules 205,
  214 look at them), and the file type comes from the extension
  (`.sls`; `.jinja`, `.jinja2`, `.j2`).
- Rule directories (`"rule"` is set): only that rule is enabled, no config.
- `_features` cases (`"rule"` is absent): all rules are enabled and the
  case's configuration applies: `salz.toml` if present, else `.salt-lint`
  if present.
- `"salt_version"` set: the version rules (301, 302) check against that Salt
  version (`--salt-version`). Templates a case imports (`map.jinja`,
  `defaults.yaml`) are looked up relative to the case directory.
- Findings are compared as a set of `(file, line, rule)`; order does not
  matter. A file with no entry in `findings` must produce no findings.
- Bytes are exact (`.gitattributes` disables line-ending conversion): CRLF
  files, trailing whitespace, BOMs and non-ASCII spaces are deliberate.

## `expected.json`

```json
{
  "rule": "211",
  "findings": [ { "file": "fail/no_space.sls", "line": 3, "rule": "211" } ],
  "upstream_diverges": [ { "file": "fail/no_space.sls", "reason": "…" } ],
  "origin": { "fail/no_space.sls": "salz (own edge case)" }
}
```

| Key | Meaning |
|---|---|
| `rule` | Rule under test; absent for `_features` cases. |
| `findings` | Every expected finding; `line` is 1-based. |
| `upstream_diverges` | Files where salt-lint's result differs from `findings`, with the reason. Only used by `tools/upstream-check`; salz must always match `findings`. |
| `origin` | Where each file comes from: a salt-lint unit test (module and constant, copied byte-exact, so the leading empty line is kept) or `salz (own edge case)`. See `THIRD_PARTY_NOTICES.md`. |
| `description` | Optional, `_features` only: what the case demonstrates. |
| `salt_version` | Optional: Salt version for the version rules (`"3006"`, `"3008"`). Cases with it, or with a `salz.toml`, are salz-only: `tools/upstream-check` skips them. |
