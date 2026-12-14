#!/usr/bin/env python3
"""Check crates/salz_salt/data/extensions.toml against the version data.

Fails (exit 1) when a state module present in the oldest supported Salt
version and missing in the newest is neither provided by an extension nor
listed under [removed], or when a module is listed more than once.
"""

import json
import pathlib
import sys
import tomllib

DATA = pathlib.Path(__file__).resolve().parents[2] / "crates" / "salz_salt" / "data"


def problems(data_dir=DATA):
    versions = sorted(data_dir.glob("salt-*.json"))
    oldest = json.loads(versions[0].read_text())["states"]
    newest = json.loads(versions[-1].read_text())["states"]
    extensions = tomllib.loads((data_dir / "extensions.toml").read_text())

    seen = {}
    found = []
    for table, body in extensions.items():
        for module in body.get("states", []):
            if module in seen:
                found.append(f"{module}: listed under [{seen[module]}] and [{table}]")
            seen[module] = table
    for module in sorted(set(oldest) - set(newest)):
        if module not in seen:
            found.append(f"{module}: removed after {versions[0].stem} but not mapped")
    return found


def main():
    found = problems()
    for line in found:
        print(line)
    if found:
        sys.exit(1)
    print("extensions.toml covers every removed state module")


if __name__ == "__main__":
    main()
