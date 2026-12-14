#!/usr/bin/env python3
"""Generate salz's per-version Salt data from Salt's source code.

Reads salt/states/*.py (state modules and their functions) and the Jinja
filters, tests and globals Salt registers, and writes one JSON file:

    {"commit": ..., "jinja": {...}, "salt_version": ..., "states": {...}}

Usage:
    generate.py --tag v3008.6 --out crates/salz_salt/data/salt-3008.json
    generate.py --salt-checkout PATH --salt-version 3008.6 --commit SHA --out FILE

Standard library only.
"""

import argparse
import ast
import json
import pathlib
import subprocess
import sys
import tempfile
import warnings

SALT_REPO = "https://github.com/saltstack/salt"


def _top_level_statements(body):
    """Module-level statements, including those inside top-level if/try."""
    for node in body:
        yield node
        if isinstance(node, ast.If):
            yield from _top_level_statements(node.body)
            yield from _top_level_statements(node.orelse)
        elif isinstance(node, ast.Try):
            yield from _top_level_statements(node.body)
            for handler in node.handlers:
                yield from _top_level_statements(handler.body)
            yield from _top_level_statements(node.orelse)
            yield from _top_level_statements(node.finalbody)


def _assigned(node, name):
    """The value assigned to `name` by this statement, if any."""
    if isinstance(node, ast.Assign):
        if any(isinstance(t, ast.Name) and t.id == name for t in node.targets):
            return node.value
    elif isinstance(node, ast.AnnAssign):
        if isinstance(node.target, ast.Name) and node.target.id == name:
            return node.value
    return None


def _alias_function_target(node):
    """`name = salt.utils.functools.alias_function(fn, "name")`: the name."""
    if not (isinstance(node, ast.Assign) and len(node.targets) == 1):
        return None
    target, call = node.targets[0], node.value
    if not (isinstance(target, ast.Name) and isinstance(call, ast.Call)):
        return None
    func = call.func
    called = func.attr if isinstance(func, ast.Attribute) else getattr(func, "id", None)
    return target.id if called == "alias_function" else None


def parse_state_module(path):
    """Return (module name, set of public function names) for one file."""
    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
    name = path.stem
    functions = set()
    aliases = {}
    load = None
    for node in _top_level_statements(tree.body):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            functions.add(node.name)
            continue
        alias = _alias_function_target(node)
        if alias:
            functions.add(alias)
            continue
        value = _assigned(node, "__virtualname__")
        if isinstance(value, ast.Constant) and isinstance(value.value, str):
            name = value.value
        value = _assigned(node, "__func_alias__")
        if isinstance(value, ast.Dict):
            for k, v in zip(value.keys, value.values):
                if isinstance(k, ast.Constant) and isinstance(v, ast.Constant):
                    aliases[k.value] = v.value
        value = _assigned(node, "__load__")
        if isinstance(value, (ast.List, ast.Tuple)):
            load = {e.value for e in value.elts if isinstance(e, ast.Constant)}
    if load is not None:
        functions &= load
    public = {aliases.get(f, f) for f in functions if not f.startswith("_")}
    return name, public


def collect_states(root):
    """Map of state module name -> sorted function names."""
    states = {}
    for path in sorted((root / "salt" / "states").glob("*.py")):
        if path.name == "__init__.py":
            continue
        name, functions = parse_state_module(path)
        states.setdefault(name, set()).update(functions)
    return {name: sorted(funcs) for name, funcs in sorted(states.items())}


_DECORATORS = {"jinja_filter": "filters", "jinja_test": "tests", "jinja_global": "globals"}
_ENV_ATTRS = {"filters": "filters", "tests": "tests", "globals": "globals"}


def collect_jinja(root):
    """Names of the Jinja filters, tests and globals Salt registers."""
    found = {"filters": set(), "tests": set(), "globals": set()}
    for path in sorted((root / "salt").rglob("*.py")):
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", SyntaxWarning)
                tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
        except (SyntaxError, UnicodeDecodeError):
            continue
        for node in ast.walk(tree):
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                for dec in node.decorator_list:
                    if not isinstance(dec, ast.Call):
                        continue
                    func = dec.func
                    dec_name = func.id if isinstance(func, ast.Name) else getattr(func, "attr", None)
                    kind = _DECORATORS.get(dec_name)
                    if kind is None:
                        continue
                    arg = dec.args[0] if dec.args else None
                    if isinstance(arg, ast.Constant) and isinstance(arg.value, str):
                        found[kind].add(arg.value)
                    else:
                        found[kind].add(node.name)
            # jinja_env.filters["name"] = ... in salt/utils/templates.py
            if path.name == "templates.py" and isinstance(node, ast.Assign):
                for target in node.targets:
                    if (
                        isinstance(target, ast.Subscript)
                        and isinstance(target.value, ast.Attribute)
                        and target.value.attr in _ENV_ATTRS
                        and isinstance(target.slice, ast.Constant)
                        and isinstance(target.slice.value, str)
                    ):
                        found[_ENV_ATTRS[target.value.attr]].add(target.slice.value)
    return {kind: sorted(names) for kind, names in found.items()}


def write_data(root, salt_version, commit, out):
    data = {
        "commit": commit,
        "jinja": collect_jinja(root),
        "salt_version": salt_version,
        "states": collect_states(root),
    }
    out = pathlib.Path(out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def _git(*args, cwd=None):
    return subprocess.run(
        ["git", *args], cwd=cwd, check=True, capture_output=True, text=True
    ).stdout.strip()


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--tag", help="Salt release tag, e.g. v3008.6 (fetched)")
    source.add_argument("--salt-checkout", type=pathlib.Path, help="existing checkout")
    parser.add_argument("--salt-version", help="version string (default: from --tag)")
    parser.add_argument("--commit", help="commit (default: HEAD of the checkout)")
    parser.add_argument("--out", required=True, type=pathlib.Path)
    args = parser.parse_args(argv)

    if args.tag:
        with tempfile.TemporaryDirectory() as tmp:
            checkout = pathlib.Path(tmp) / "salt"
            _git("clone", "--quiet", "--depth", "1", "--filter=blob:none", "--sparse",
                 "--branch", args.tag, SALT_REPO, str(checkout))
            _git("sparse-checkout", "set", "--no-cone", "/salt/", cwd=checkout)
            commit = args.commit or _git("rev-parse", "HEAD", cwd=checkout)
            version = args.salt_version or args.tag.removeprefix("v")
            write_data(checkout, version, commit, args.out)
    else:
        if not args.salt_version:
            parser.error("--salt-version is required with --salt-checkout")
        commit = args.commit or _git("rev-parse", "HEAD", cwd=args.salt_checkout)
        write_data(args.salt_checkout, args.salt_version, commit, args.out)
    print(f"wrote {args.out}", file=sys.stderr)


if __name__ == "__main__":
    main()
