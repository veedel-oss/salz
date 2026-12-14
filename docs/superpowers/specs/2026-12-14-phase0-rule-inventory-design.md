# Phase 0 – Rule inventory and test fixtures (design)

## Intent

Build a reference for salt-lint's behaviour before any Rust rule code exists.
Phase 1 (feature parity) is "done" when salz passes these fixtures. The fixtures
describe the *correct* behaviour; salt-lint is only a temporary yardstick.

## Upstream baseline

- salt-lint `main` @ `172f9121d82ff8452f7852877ccf34b33b50db8e` (2026-05-06).
- Latest release on PyPI: 0.9.2 (2023-02-09). main differs from 0.9.2 in one
  rule fix only (210, time-format false positive). Documented in `docs/rules.md`.
- 32 rules: 201–214, 216, 217, 219, 901–915. IDs 215 and 218 were removed
  upstream (documented, not reused).
- Upstream license: MIT (Warpnet B.V.), with bundled ansible-lint code under MIT
  (Will Thames, Ansible by Red Hat); test files carry additional copyright lines.

## Decisions

- **Fixtures encode correct behaviour.** Where salt-lint differs (false
  positive / false negative), the fixture still holds the correct result and the
  divergence is marked in `expected.json` (`upstream_diverges`) with a reason
  in `docs/rules.md`. The upstream check accepts marked divergences only.
- **Upstream comparison is temporary scaffolding** (`tools/upstream-check/`),
  used to track coverage during Phase 1. It may be deleted later; nothing in
  salz depends on it. It never rewrites `expected.json`.
- **Language-agnostic fixtures:** plain files + JSON only.

## Fixture layout

```
tests/fixtures/<rule-id>/
  fail/…          files that must trigger the rule
  pass/…          files that must not trigger it
  expected.json
tests/fixtures/_features/<case>/
  .salt-lint      config under test (when relevant)
  …files…
  expected.json
```

`expected.json` (per directory):

```json
{
  "rule": "201",
  "findings": [ { "file": "fail/basic.sls", "line": 3, "rule": "201" } ],
  "upstream_diverges": [ { "file": "pass/x.sls", "reason": "…" } ],
  "origin": { "fail/basic.sls": "salt-lint tests/unit/TestTrailingWhitespaceRule.py" }
}
```

- Rule fixture dirs: only findings of the rule under test are compared; every
  file under `pass/` must produce none for that rule.
- `_features/` dirs: all findings are compared (the config decides what runs).
- Origin is recorded in JSON, not in the file, so line numbers stay intact.
- Filename-driven rules (205 extension, 214 dotted name) use non-`.sls` or
  dotted file names; rules applying to Jinja (202, 206, 209, 211) also get
  `.jinja` fixtures.
- Multi-line regex rules (219, 901) report the last line of the match; noqa
  applies to the whole matched block. Captured in fixtures and the doc.

## Feature fixtures

`# noqa` (bare and per rule ID), `exclude_paths`, `skip_list`, per-rule
`ignore` paths, tags selection, as `.salt-lint` allows them.

## Deliverables

1. `LICENSE-MIT`, `LICENSE-APACHE`, `license = "MIT OR Apache-2.0"`,
   `THIRD_PARTY_NOTICES.md`.
2. `docs/rules.md`: one table row per rule (ID, description, tags, severity,
   file types, detection logic), removed IDs, 0.9.2 vs main, discrepancies.
3. `tests/fixtures/**` as above, starting from upstream unit tests, then own
   edge cases.
4. `tools/upstream-check/` validation script; results recorded in `rules.md`.

Small commits per step / per rule group; `cargo fmt`, `clippy -D warnings`,
`cargo test` stay green.
