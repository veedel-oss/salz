"""Tests for the field-test report helpers."""

import unittest

import run


class ParseTest(unittest.TestCase):
    def test_parse_failure(self):
        line = (
            "nginx/init.sls: not rendered: jinja: unknown filter: "
            "filter nope is unknown (in nginx/map.jinja:3)"
        )
        self.assertEqual(
            run.parse_failure(line),
            ("nginx/init.sls", "jinja: unknown filter: filter nope is unknown"),
        )

    def test_parse_failure_ignores_other_lines(self):
        self.assertIsNone(run.parse_failure("Checking nginx/init.sls"))
        self.assertIsNone(run.parse_failure("  | ^ cannot deserialize"))

    def test_yaml_positions_are_dropped(self):
        line = "a.sls: not rendered: yaml: error: line 3 column 5: did not find expected key"
        self.assertEqual(
            run.parse_failure(line), ("a.sls", "yaml: error: did not find expected key")
        )

    def test_group_failures(self):
        lines = [
            "a.sls: not rendered: jinja: unknown filter: x (in a.sls:1)",
            "b.sls: not rendered: yaml: error: line 1 column 1: bad",
            "c.sls: not rendered: jinja: unknown filter: x (in c.sls:9)",
            "Checking d.sls",
        ]
        self.assertEqual(
            run.group_failures(lines),
            [("jinja: unknown filter: x", 2), ("yaml: error: bad", 1)],
        )


if __name__ == "__main__":
    unittest.main()
