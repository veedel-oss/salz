#!/usr/bin/env python3
"""Run the original salt-lint against salz's fixtures and report differences.

Temporary scaffolding for Phase 1: shows which fixtures upstream salt-lint
agrees with. It never modifies fixtures. Standard library only.

Usage:
    check.py --salt-lint /path/to/venv/bin/salt-lint [--fixtures tests/fixtures] [--markdown]

Cases salt-lint cannot run (an `expected.json` with `salt_version`, or a
`salz.toml` in the case) are reported as `salz-only` and skipped.

Exit status: 0 when every difference is a declared `upstream_diverges` entry,
1 otherwise.
"""
import argparse
import json
import os
import subprocess
import sys
import tempfile

IGNORED = {"expected.json", ".salt-lint", "salz.toml"}


def salz_only(case_dir, expected):
    """Cases salt-lint cannot run: version checks or a native salz.toml."""
    return "salt_version" in expected or os.path.exists(os.path.join(case_dir, "salz.toml"))


def case_files(case_dir):
    files = []
    for root, _, names in os.walk(case_dir):
        for name in names:
            rel = os.path.relpath(os.path.join(root, name), case_dir)
            if rel not in IGNORED:
                files.append(rel)
    return sorted(files)


def run_salt_lint(salt_lint, case_dir, files, rule, empty_config):
    config = ".salt-lint" if os.path.exists(os.path.join(case_dir, ".salt-lint")) else empty_config
    cmd = [salt_lint, "--json", "--nocolor", "-c", config]
    if rule:
        cmd += ["-t", rule]
    cmd += files
    # salt-lint always reads stdin when it is not a TTY; give it an empty pipe
    # and drop the findings for the resulting temporary file below.
    proc = subprocess.run(cmd, cwd=case_dir, input="", capture_output=True, text=True)
    if proc.returncode not in (0, 2):
        raise RuntimeError(f"{case_dir}: salt-lint exited {proc.returncode}: {proc.stdout}{proc.stderr}")
    # With verbosity > 0, salt-lint prints "Examining ..." lines before the JSON.
    json_lines = [line for line in proc.stdout.splitlines() if line.startswith("[")]
    if proc.returncode == 2 and len(json_lines) != 1:
        raise RuntimeError(f"{case_dir}: salt-lint error: {proc.stdout}{proc.stderr}")
    findings = json.loads(json_lines[0]) if json_lines else []
    wanted = set(files)
    return {(f["filename"], f["linenumber"], f["id"]) for f in findings if f["filename"] in wanted}


def check_case(salt_lint, case_dir, empty_config):
    expected = json.load(open(os.path.join(case_dir, "expected.json"), encoding="utf-8"))
    rule = expected.get("rule")
    files = case_files(case_dir)
    actual = run_salt_lint(salt_lint, case_dir, files, rule, empty_config)
    want = {(f["file"], f["line"], f["rule"]) for f in expected["findings"]}
    diverges = {d["file"]: d["reason"] for d in expected.get("upstream_diverges", [])}

    results = []
    for path in files:
        w = sorted(x[1:] for x in want if x[0] == path)
        a = sorted(x[1:] for x in actual if x[0] == path)
        if w == a:
            status = "stale-divergence" if path in diverges else "ok"
        else:
            status = "declared-divergence" if path in diverges else "MISMATCH"
        results.append({"file": path, "status": status, "expected": w, "upstream": a})
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--salt-lint", required=True, help="path to the salt-lint executable")
    parser.add_argument("--fixtures", default=os.path.join(os.path.dirname(__file__), "..", "..", "tests", "fixtures"))
    parser.add_argument("--markdown", action="store_true", help="print a Markdown summary table")
    args = parser.parse_args()

    salt_lint = os.path.abspath(args.salt_lint)
    root = os.path.abspath(args.fixtures)
    cases = []
    for name in sorted(os.listdir(root)):
        path = os.path.join(root, name)
        if name == "_features":
            cases += [os.path.join(path, c) for c in sorted(os.listdir(path))]
        elif os.path.isdir(path):
            cases.append(path)

    failed = False
    rows = []
    with tempfile.NamedTemporaryFile("w", suffix=".salt-lint") as empty:
        for case in cases:
            if not os.path.exists(os.path.join(case, "expected.json")):
                continue
            name = os.path.relpath(case, root)
            with open(os.path.join(case, "expected.json")) as f:
                expected = json.load(f)
            if salz_only(case, expected):
                print(f"{'salz-only':20} {name}: not run (salt-lint has no equivalent)", file=sys.stderr)
                rows.append((name, len(case_files(case)), {"salz-only": len(case_files(case))}))
                continue
            results = check_case(salt_lint, case, empty.name)
            counts = {}
            for r in results:
                counts[r["status"]] = counts.get(r["status"], 0) + 1
                if r["status"] in ("MISMATCH", "stale-divergence"):
                    failed = True
                if r["status"] != "ok":
                    print(f"{r['status']:20} {name}/{r['file']}: expected {r['expected']} upstream {r['upstream']}",
                          file=sys.stderr)
            rows.append((name, len(results), counts))

    if args.markdown:
        print("| Case | Files | Agree | Declared divergence | Mismatch | Stale |")
        print("|---|---:|---:|---:|---:|---:|")
        for name, total, c in rows:
            print(f"| `{name}` | {total} | {c.get('ok', 0)} | {c.get('declared-divergence', 0)} "
                  f"| {c.get('MISMATCH', 0)} | {c.get('stale-divergence', 0)} |")
    else:
        for name, total, c in rows:
            print(f"{name:30} {total:3} files  " + ", ".join(f"{k}={v}" for k, v in sorted(c.items())))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
