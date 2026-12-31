"""Evidence flows through the public CLI, with no models or external actions."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

CLI = Path(__file__).resolve().parents[1] / "bin" / "harness"


class Evaluations(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("HARNESS_")}
        self.env.update(HARNESS_ROOT=temp.name, HARNESS_PYTHON=sys.executable)
        self.call("environment", "ensure", "shop")

    def call(self, *args, error=None):
        result = subprocess.run(
            [CLI, "--json", "--environment", "shop", *args],
            capture_output=True,
            text=True,
            timeout=10,
            env=self.env,
        )
        self.assertEqual(result.returncode, 2 if error else 0, result.stdout + result.stderr)
        data = json.loads(result.stdout)
        if error:
            self.assertEqual(data["error"]["code"], error)
            return
        return data["data"]

    def prepare(self, variant, case="native-routing", conditions="fixed mock host", **kwargs):
        return self.call(
            "eval", "prepare", case, "--variant", variant, "--conditions", conditions, **kwargs
        )

    def observe(self, trial, outcome, **kwargs):
        return self.call(
            "eval",
            "record",
            trial,
            "--outcome",
            outcome,
            "--source",
            "fixture",
            "--evidence",
            "The host observed a native call.",
            **kwargs,
        )

    def test_freezes_the_incident_and_withholds_judgment_from_the_subject(self):
        path = "environments/shop/evaluations/cases/checkout.md"
        case = "# Checkout\n## Source\nIssue 4\n## Scenario\nTest cart\n## Criteria\nTax included"
        saved = self.call("record", "write", path, "--text", case)
        catalog = self.call("eval", "cases")["items"]
        self.assertIn({"case": "checkout", "bundled": False}, catalog)
        trial = self.prepare("old", "checkout")
        self.assertEqual(trial, {"trial": trial["trial"], "scenario": "Test cart"})
        self.call(
            "record",
            "write",
            path,
            "--revision",
            saved["revision"],
            "--text",
            case.replace("Tax included", "Tax excluded"),
        )
        self.observe(trial["trial"], "fail")
        frozen = self.call("eval", "show", trial["trial"])
        self.assertEqual(frozen["criteria"], "Tax included")
        self.assertEqual(frozen["revision"], saved["revision"])
        self.assertEqual(frozen["source"], "Issue 4")
        self.assertEqual(frozen["result"]["source"], "fixture")
        self.observe(self.prepare("new", "checkout")["trial"], "pass")
        rows = self.call("eval", "compare", "old", "new")["items"]
        self.assertEqual(len(rows), 2)
        self.assertFalse(any(row["comparable"] for row in rows))
        repeat = self.call("eval", "repeat", trial["trial"], "--variant", "new")
        self.assertNotEqual(repeat["trial"], trial["trial"])
        self.assertEqual(repeat["scenario"], trial["scenario"])
        saved_repeat = self.call("eval", "show", repeat["trial"])
        self.assertNotIn("result", saved_repeat)
        self.assertEqual(saved_repeat["criteria"], "Tax included")
        self.assertEqual(saved_repeat["conditions"], frozen["conditions"])
        self.observe(repeat["trial"], "pass")
        rows = self.call("eval", "compare", "old", "new")["items"]
        self.assertEqual([r["revision"] for r in rows if r["comparable"]], [saved["revision"]])

    def test_bundled_case_catalog_only_exposes_scenarios_to_the_subject(self):
        catalog = self.call("eval", "cases")["items"]
        self.assertTrue(catalog)
        for entry in catalog:
            self.assertTrue(entry["bundled"])
            trial = self.prepare("test", entry["case"])
            self.assertEqual(set(trial), {"trial", "scenario"})
            self.assertTrue(trial["scenario"])

    def test_repeats_distinguish_missing_inconclusive_and_changed_inputs(self):
        self.observe(self.prepare("before")["trial"], "fail")
        self.observe(self.prepare("after")["trial"], "pass")
        self.observe(self.prepare("after")["trial"], "inconclusive")
        self.prepare("after")
        self.observe(self.prepare("after", conditions="different host")["trial"], "fail")
        rows = self.call("eval", "compare", "before", "after")["items"]
        changed, matched = sorted(rows, key=lambda row: row["comparable"])
        self.assertFalse(changed["comparable"])
        self.assertIsNone(changed["baseline"]["pass_rate"])
        self.assertTrue(matched["comparable"])
        self.assertEqual(matched["baseline"]["pass_rate"], 0)
        self.assertEqual(matched["candidate"]["pass_rate"], 1)
        self.assertEqual(matched["candidate"]["inconclusive"], 1)
        self.assertEqual(matched["candidate"]["pending"], 1)
        self.assertEqual(self.call("eval", "list", "--limit", "2")["next_offset"], 2)

    def test_only_one_judgment_can_win_even_when_operators_race(self):
        trial = self.prepare("v1", "lead-ownership")["trial"]
        command = [
            CLI,
            "--json",
            "--environment",
            "shop",
            "eval",
            "record",
            trial,
            "--source",
            "fixture",
            "--evidence",
            "Scope ownership confirmed.",
            "--outcome",
            "pass",
        ]

        def record():
            return json.loads(
                subprocess.run(command, env=self.env, capture_output=True, timeout=10).stdout
            )

        with ThreadPoolExecutor(max_workers=2) as pool:
            futures = [pool.submit(record), pool.submit(record)]
            results = [f.result() for f in futures]
        self.assertEqual(sum(response["ok"] for response in results), 1)
        self.assertEqual(next(r["error"]["code"] for r in results if not r["ok"]), "conflict")

    def test_work_scope_and_linked_observations(self):
        self.call("work", "create", "tax", "--title", "Tax", "--purpose", "Clarify invoicing.")
        operator = ("--work", "tax")
        linked = self.call(
            *operator, "session", "link", "--host", "example", "--native-id", "t-432"
        )["session"]["id"]
        other = self.call("session", "link", "--host", "example", "--native-id", "t-555")[
            "session"
        ]["id"]
        trial = self.call(
            *operator, "eval", "prepare", "permission", "--variant", "v1", "--conditions", "lab"
        )["trial"]
        self.call("eval", "show", trial, error="not_found")
        save = (
            *operator,
            "eval",
            "record",
            trial,
            "--outcome",
            "pass",
            "--evidence",
            "Asked for permission.",
            "--session",
        )
        self.call(*save, other, error="not_found")
        self.assertEqual(self.call(*save, linked)["result"]["session"], linked)
        self.assertEqual(self.call("eval", "list")["items"], [])

    def test_malformed_or_out_of_scope_inputs_do_not_create_trials(self):
        self.prepare("v1", "../permission", error="invalid_id")
        self.prepare("v1", conditions=" ", error="invalid_evaluation")
        path = "environments/shop/evaluations/cases/incomplete.md"
        self.call("record", "write", path, "--text", "# Missing criteria\n## Scenario\nTest")
        self.prepare("v1", "incomplete", error="invalid_case")
        self.assertEqual(self.call("eval", "list")["items"], [])
        (self.root / "environments/shop/evaluations/trials").symlink_to(self.root)
        self.prepare("v1", error="invalid_path")
