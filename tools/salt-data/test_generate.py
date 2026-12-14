"""Tests for generate.py against the fake Salt tree in testdata/."""

import json
import pathlib
import tempfile
import unittest

import generate

TESTDATA = pathlib.Path(__file__).parent / "testdata"


class StatesTest(unittest.TestCase):
    def setUp(self):
        self.states = generate.collect_states(TESTDATA)

    def test_virtualname_overrides_file_stem(self):
        self.assertIn("pkg", self.states)
        self.assertNotIn("pkgng", self.states)

    def test_file_stem_without_virtualname(self):
        self.assertEqual(self.states["plain"], ["optional", "present"])

    def test_private_functions_skipped(self):
        self.assertNotIn("_helper", self.states["pkg"])
        self.assertNotIn("__virtual__", self.states["pkg"])

    def test_func_alias_renames(self):
        self.assertEqual(self.states["pkg"], ["installed", "list"])

    def test_alias_function_assignments_collected(self):
        self.assertEqual(
            self.states["aliased"], ["fire_master", "send", "wait", "watch"]
        )

    def test_dunder_load_restricts(self):
        self.assertEqual(self.states["restricted"], ["visible"])

    def test_same_virtualname_merges_functions(self):
        self.assertEqual(
            self.states["x509"], ["certificate_managed", "private_key_managed"]
        )

    def test_package_init_is_not_a_module(self):
        self.assertNotIn("__init__", self.states)


class JinjaTest(unittest.TestCase):
    def test_jinja_decorators_collected(self):
        jinja = generate.collect_jinja(TESTDATA)
        self.assertEqual(jinja["filters"], ["indent", "to_bool", "unique"])
        self.assertEqual(jinja["tests"], ["list", "match"])
        self.assertEqual(jinja["globals"], ["odict", "raise"])


class OutputTest(unittest.TestCase):
    def test_output_is_sorted_and_stable(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = pathlib.Path(tmp) / "a.json"
            generate.write_data(TESTDATA, "3008.6", "abc123", out)
            first = out.read_text()
            generate.write_data(TESTDATA, "3008.6", "abc123", out)
            self.assertEqual(first, out.read_text())
            data = json.loads(first)
            self.assertEqual(
                list(data), ["commit", "jinja", "salt_version", "states"]
            )
            self.assertEqual(data["salt_version"], "3008.6")
            self.assertEqual(list(data["states"]), sorted(data["states"]))
            self.assertTrue(first.endswith("\n"))


if __name__ == "__main__":
    unittest.main()
