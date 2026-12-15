"""Run salz's version checks on public Salt formulas and summarise them.

    run.py --salz target/release/salz --work /tmp/field [--repo nginx-formula]

Each repository in repos.toml is cloned into --work at its pinned commit and
checked with --salt-version 3006 and 3008 (rules 301 and 302 only). The
report lists the findings, to be judged by hand, and why files did not
render.
"""

import argparse
import collections
import json
import pathlib
import re
import subprocess
import sys
import tomllib

HERE = pathlib.Path(__file__).parent
VERSIONS = ("3006", "3008")
NOT_RENDERED = re.compile(r"^(?P<path>.+?): not rendered: (?P<reason>.*)$")
LOCATION = re.compile(r"\s*\(in [^)]*\)")
YAML_POSITION = re.compile(r"line \d+ column \d+: ")


def parse_failure(line):
    """(path, reason) of a `-v` "not rendered" line, without positions."""
    m = NOT_RENDERED.match(line)
    if not m:
        return None
    reason = YAML_POSITION.sub("", LOCATION.sub("", m["reason"])).strip()
    return m["path"], reason


def group_failures(lines):
    """[(reason, count)], most frequent first, then by reason."""
    counts = collections.Counter(
        f[1] for f in map(parse_failure, lines) if f is not None
    )
    return sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))


def checkout(repo, work):
    """Clone `repo` into `work` (once) and check out its pinned commit."""
    path = work / repo["name"]
    if not path.exists():
        subprocess.run(
            ["git", "clone", "--quiet", "--filter=blob:none", "--no-checkout",
             repo["url"], str(path)],
            check=True,
        )
    subprocess.run(
        ["git", "-C", str(path), "checkout", "--quiet", "--detach", repo["commit"]],
        check=True,
    )
    return path


def write_config(path, repo):
    config = path / "salz-field-test.toml"
    roots = ", ".join(json.dumps(r) for r in repo.get("file_roots", ["."]))
    config.write_text(f'file_roots = [{roots}]\nselect = ["version"]\n')
    return config


def check(salz, path, config, version):
    """(findings, stderr lines) of one salz run."""
    proc = subprocess.run(
        [salz, "check", "-v", "--output-format", "json", "--config", str(config),
         "--salt-version", version, "."],
        cwd=path, capture_output=True, text=True,
    )
    if proc.returncode not in (0, 1):
        sys.exit(f"salz failed in {path}:\n{proc.stderr}")
    return json.loads(proc.stdout or "[]"), proc.stderr.splitlines()


def report(repo, path, salz):
    sls = sorted(
        p.relative_to(path).as_posix()
        for p in path.rglob("*.sls")
        if ".git" not in p.parts
    )
    print(f"## {repo['name']} @ {repo['commit'][:7]}: {len(sls)} SLS files")
    config = write_config(path, repo)
    for version in VERSIONS:
        findings, stderr = check(salz, path, config, version)
        failed = {f[0] for f in map(parse_failure, stderr) if f is not None}
        counts = collections.Counter(f["id"] for f in findings)
        print(
            f"### Salt {version}: rendered {len(sls) - len(failed)}/{len(sls)}, "
            f"301: {counts['301']}, 302: {counts['302']}"
        )
        for f in sorted(findings, key=lambda f: (f["filename"], f["linenumber"])):
            print(f"- {f['filename']}:{f['linenumber']} {f['id']} {f['message']}")
        for reason, count in group_failures(stderr):
            print(f"- not rendered ({count}): {reason}")
    print()


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--salz", required=True, help="the salz binary")
    parser.add_argument("--work", required=True, type=pathlib.Path,
                        help="scratch directory for the clones")
    parser.add_argument("--repo", help="only this repository")
    args = parser.parse_args()
    repos = tomllib.loads((HERE / "repos.toml").read_text())["repo"]
    args.work.mkdir(parents=True, exist_ok=True)
    salz = str(pathlib.Path(args.salz).resolve())
    for repo in repos:
        if args.repo and repo["name"] != args.repo:
            continue
        report(repo, checkout(repo, args.work), salz)


if __name__ == "__main__":
    main()
