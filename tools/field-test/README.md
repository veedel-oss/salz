# tools/field-test

Runs salz's version checks (301, 302) on public Salt formulas, so wrong
findings and render failures on real-world code show up before a release.
The results of the last run are in [`docs/field-test.md`](../../docs/field-test.md).

```sh
cargo build --release
python3 tools/field-test/run.py --salz target/release/salz --work /tmp/salz-field
python3 tools/field-test/run.py --salz target/release/salz --work /tmp/salz-field --repo nginx-formula
```

- `repos.toml` lists the repositories, each pinned to a commit, with its
  `file_roots` (default `["."]`). Update the pins on purpose, not by habit.
- Each repository is cloned into `--work` (outside this repository) and
  checked with `--salt-version 3006` and `3008`.
- The report lists every 301/302 finding, to be judged by hand against the
  Salt source, and the reasons files did not render.
- Nothing from the formulas is copied into this repository: a wrong finding
  is reproduced with a minimal fixture written by hand.

Tests: `python3 -m unittest discover -s tools/field-test`.
