#!/usr/bin/env python3
"""Draft crates/salz_salt/data/extensions.toml from the Salt extension repos.

Lists the repositories of the salt-extensions GitHub organisation (plus a few
under saltstack), reads the state modules each one ships (`states/*.py`,
`__virtualname__` or file stem) and its package name (pyproject.toml or
setup.cfg), and writes one table per extension. Modules that left Salt core
between the oldest and newest data file and that no maintained extension
provides go under [removed].

`community-extensions-holding` is skipped: it archives the removed modules but
is not a maintained, installable extension.

Needs the `gh` CLI (authenticated). The output is a draft: review the diff
before committing.

Usage:
    scan_extensions.py --out crates/salz_salt/data/extensions.toml
"""

import argparse
import base64
import datetime
import json
import pathlib
import re
import subprocess
import sys

DATA = pathlib.Path(__file__).resolve().parents[2] / "crates" / "salz_salt" / "data"
EXTRA_REPOS = ["saltstack/salt-ext-modules-vmware"]
SKIP_REPOS = {"salt-extensions/community-extensions-holding"}


def gh(path):
    r = subprocess.run(["gh", "api", path], capture_output=True, text=True)
    return json.loads(r.stdout) if r.returncode == 0 else None


def gh_text(repo, path):
    c = gh(f"repos/{repo}/contents/{path}")
    if not c or not c.get("content"):
        return None
    return base64.b64decode(c["content"]).decode("utf-8", "replace")


def canonical(name):
    """PEP 503 normalisation, as pip compares package names."""
    return re.sub(r"[-_.]+", "-", name).lower()


def package_name(repo):
    text = gh_text(repo, "pyproject.toml")
    if text:
        m = re.search(r'^\[project\][^\[]*?^name\s*=\s*"([^"]+)"', text, re.M | re.S)
        if m:
            return m.group(1)
    text = gh_text(repo, "setup.cfg")
    if text:
        m = re.search(r"^name\s*=\s*(\S+)", text, re.M)
        if m:
            return m.group(1)
    return None


def state_modules(repo, branch):
    tree = gh(f"repos/{repo}/git/trees/{branch}?recursive=1") or {"tree": []}
    modules = set()
    for entry in tree["tree"]:
        path = entry["path"]
        if not re.search(r"(^|/)states/[^/]+\.py$", path) or "/tests/" in "/" + path:
            continue
        if path.endswith("__init__.py"):
            continue
        text = gh_text(repo, path) or ""
        m = re.search(r"^__virtualname__\s*=\s*[\"']([^\"']+)[\"']", text, re.M)
        modules.add(m.group(1) if m else pathlib.PurePath(path).stem)
    return modules


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", required=True, type=pathlib.Path)
    args = parser.parse_args(argv)

    repos = [
        f"salt-extensions/{r['name']}"
        for page in [gh("orgs/salt-extensions/repos?per_page=100&page=1"),
                     gh("orgs/salt-extensions/repos?per_page=100&page=2")]
        for r in (page or [])
        if not r["archived"]
    ] + EXTRA_REPOS

    extensions = {}
    for repo in sorted(set(repos) - SKIP_REPOS):
        meta = gh(f"repos/{repo}")
        if not meta:
            continue
        modules = state_modules(repo, meta["default_branch"])
        name = package_name(repo)
        if modules and name:
            extensions[canonical(name)] = (meta["html_url"], sorted(modules))
            print(f"{repo}: {name} {sorted(modules)}", file=sys.stderr)

    versions = sorted(DATA.glob("salt-*.json"))
    oldest = json.loads(versions[0].read_text())["states"]
    newest = json.loads(versions[-1].read_text())["states"]
    provided = {m for _, mods in extensions.values() for m in mods}
    removed = sorted(m for m in set(oldest) - set(newest) if m not in provided)

    lines = [
        "# State modules provided by Salt extensions, and modules removed from",
        "# Salt core without a maintained successor.",
        f"# Drafted by tools/salt-data/scan_extensions.py on {datetime.date.today()}",
        "# from the salt-extensions GitHub organisation; reviewed by hand.",
        "# Table names are package names normalised as pip does (PEP 503).",
        "",
    ]
    for name, (url, modules) in sorted(extensions.items()):
        lines += [f"[{name}]", f'url = "{url}"', "states = ["]
        lines += [f'    "{m}",' for m in modules]
        lines += ["]", ""]
    lines += ["[removed]", "states = ["]
    lines += [f'    "{m}",' for m in removed]
    lines += ["]"]
    args.out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {args.out}", file=sys.stderr)


if __name__ == "__main__":
    main()
