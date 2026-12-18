# Changelog

All notable changes to salz are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and salz follows
[Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-15

The first release: an independent successor to
[salt-lint](https://github.com/warpnet/salt-lint), as a single static binary.

### Added

- The rules of salt-lint, with the same IDs: formatting (201–214, 216, 217,
  219) and deprecation (901–915). Where salz differs from salt-lint, the difference
  is declared in [`docs/rules.md`](docs/rules.md).
- Salt version checks for Salt 3006 and 3008 (`salt_version` or
  `--salt-version`):
  - 301 reports a state module the version does not have, and names the
    Salt extension that provides it;
  - 302 reports an unknown function of a state module, with a suggestion.
  SLS files are rendered with stand-ins for `salt`, `pillar` and `grains`
  to see their states. The checks were run on eight public formulas
  ([`docs/field-test.md`](docs/field-test.md)).
- Configuration in `salz.toml`, including `extensions` (installed Salt
  extensions) and `file_roots` (where templates are looked up). An
  existing `.salt-lint` is read as is.
- `# noqa` and `# noqa: <ids>` per line.
- `salz check` for paths, globs and stdin; `salz rule` and `salz tag`.
- Text and JSON output, with defined exit codes.
- A pre-commit hook.
- Static Linux binaries for x86_64 and aarch64.

[0.1.0]: https://github.com/veedel-oss/salz/releases/tag/v0.1.0
