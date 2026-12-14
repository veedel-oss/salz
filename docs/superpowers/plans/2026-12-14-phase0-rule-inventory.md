# Phase 0 – Rule Inventory & Fixtures Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Document every salt-lint rule and produce language-agnostic fixtures that define correct behaviour for salz.

**Architecture:** Plain files + JSON under `tests/fixtures/`; a temporary Python checker under `tools/upstream-check/` runs salt-lint (local checkout, isolated venv) against them and reports differences. No Rust rule code in this phase.

**Tech Stack:** Rust (cargo scaffold only), Python 3 (checker, stdlib only), salt-lint @ `172f9121d82ff8452f7852877ccf34b33b50db8e`.

**Spec:** `docs/superpowers/specs/2026-12-14-phase0-rule-inventory-design.md`

## Global Constraints

- License: `MIT OR Apache-2.0`; upstream (MIT, Warpnet B.V. + ansible-lint MIT) credited in `THIRD_PARTY_NOTICES.md`.
- Fixtures encode correct behaviour; upstream deviations are marked `upstream_diverges` with a reason, never silently adjusted.
- Fixture content copied from upstream tests is byte-exact (extracted by import, leading newline kept) so upstream's asserted line numbers stay valid.
- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` stay green after every commit.

## Review Focus

- CRLF line endings: 201 must not flag a bare `\r`; line numbers unchanged.
- Multibyte text: 204 counts characters, not bytes (160 chars of `ä` passes, 161 fails).
- Jinja `{% raw %}` blocks: two raw blocks in one file — text *between* them must still be checked (upstream bug, greedy regex).
- noqa syntax variants: `# noqa: 204`, `# noqa 204`, `# noqa:204`, bare `# noqa`, noqa inside multi-line matches (219/901).
- Filename-driven rules: extensionless / `.SLS` / dotted names; Jinja-only file types (`.jinja`, `.jinja2`, `.j2`).

---

### Task 1: Licensing

**Files:** Create `LICENSE-MIT`, `LICENSE-APACHE`, `THIRD_PARTY_NOTICES.md`, `README.md` (License section only); Workspace metadata already in root `Cargo.toml` (`[workspace.package]`); crate lives in `crates/salz/`.

- [ ] Write files (Apache-2.0 full text, MIT text with "Copyright (c) 2026 The salz contributors").
- [ ] `THIRD_PARTY_NOTICES.md`: salt-lint MIT text (Warpnet B.V. 2020, 2023), ansible-lint MIT text (Will Thames 2013-2018, Ansible by Red Hat 2018), additional test copyright (Yury Bushmelev 2021), commit hash, which fixtures derive from it.
- [ ] Verify: `cargo fmt --check && cargo clippy -- -D warnings && cargo test`. Commit.

### Task 2: `docs/rules.md`

- [ ] Table, one row per rule (201–214, 216, 217, 219, 901–915): ID, short description, tags, severity, file types, detection logic (exact regex/condition), engine (line/fulltext).
- [ ] Sections: engine semantics (comment-line skip, raw-block blanking, noqa parsing, tags/skip/ignore resolution, exclude prefix match, config discovery, exit codes 0/2), removed IDs 215/218, 0.9.2 vs main (210 time fix), discrepancies (filled by Task 6), open questions (debatable behaviour kept as upstream).
- [ ] Commit.

### Task 3: Fixture format + upstream-derived fixtures

**Files:** `tests/fixtures/README.md` (format), `tests/fixtures/<id>/{pass,fail}/*`, `expected.json`.

`expected.json`: `{"rule": "<id>", "findings": [{"file","line","rule"}], "upstream_diverges": [{"file","reason"}], "origin": {"<file>": "<source>"}}`. Semantics: lint every file in the dir with only `<id>` enabled, compare findings as a set.

- [ ] Extract test strings from upstream test modules by import (scratch script), write as files, set `origin`.
- [ ] Fill `findings` from rule intent + upstream's asserted counts/lines.
- [ ] Commit per rule group (whitespace/length 201–205, 212–214; mode/octal 207/208/210; Jinja 202/206/209/211; typos 216/217; 219; deprecations 213, 901–915).

### Task 4: Own edge cases

- [ ] Per rule add pass/fail edge cases incl. Review Focus items; mark upstream bugs in `upstream_diverges`. Commit per group.

### Task 5: Feature fixtures (`tests/fixtures/_features/<case>/`)

Each case: `.salt-lint` (optional), files, `expected.json` with `"args"` (CLI args relative to case dir) and full `findings`.
- [ ] noqa variants; `skip_list` (id and tag); `tags` (id and tag); `exclude_paths` (file and dir prefix); `rules: <id|tag>: ignore:` gitwildmatch; verbosity is output-only (no fixture). Commit.

### Task 6: Upstream check

**Files:** `tools/upstream-check/check.py`, `tools/upstream-check/README.md`.

- [ ] `check.py --salt-lint <path-to-binary>`: per fixture dir, run with cwd = dir, relative file paths, `--json`, stdin = empty pipe filtered out, `-t <id>` for rule dirs, `-c <empty file>` unless the case has `.salt-lint`; compare to expected; a mismatch is OK only if the file is listed in `upstream_diverges`; also report listed divergences that *don't* diverge (stale). Exit non-zero on unexpected mismatches.
- [ ] Run, record results in `docs/rules.md` (Discrepancies). Commit.
