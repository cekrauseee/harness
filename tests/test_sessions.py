"""Exercise native link ownership, narrow telemetry and managed session provenance."""

import json
import sqlite3
import subprocess

from test_contracts import CLI, CliCase


class Sessions(CliCase):
    def command(self, *args, env="app", error=None):
        result = self.call("--environment", env, *args, ok=not error)
        if error:
            self.assertEqual(result["code"], error)
            return
        return result

    def hook(self, payload, **scope):
        result = subprocess.run(
            [CLI, "hook", "--host", "claude"],
            env=dict(self.env, **scope),
            input=json.dumps(payload),
            capture_output=True,
            text=True,
            timeout=10,
            check=True,
        )
        self.assertFalse(result.stderr)
        return json.loads(result.stdout)

    def test_references_are_idempotent_and_distinct_across_hosts_and_machines(self):
        self.command("environment", "ensure", "other")
        self.command("work", "create", "pay", "--title", "Pay", "--purpose", "Pay faster")
        link = ("session", "link", "--host", "any", "--native-id", "thread.4")
        item = self.command("--work", "pay", *link)
        key = item["session"]["id"]
        same = self.command("--work", "pay", *link)
        self.assertEqual(same, {"created": False, "session": item["session"]})
        self.command(*link, env="other", error="conflict")
        self.command("session", "show", key, env="other", error="not_found")
        self.command("telemetry", "record", key, "--tool", "run", env="other", error="not_found")
        remote = self.command(*link, "--machine", "remote")["session"]["id"]
        self.command(
            "--work", "pay", "telemetry", "summary", "--session", remote, error="not_found"
        )
        self.command("session", "link", "--host", "codex", "--native-id", "thread.4")
        self.assertEqual(len(self.command("session", "list")["items"]), 3)
        self.assertEqual(self.command("session", "list", "--limit", "2")["next_offset"], 2)
        self.assertEqual(
            self.command("--work", "pay", "session", "list")["items"], [item["session"]]
        )
        self.assertEqual(self.command("session", "show", key)["attempts"], [])

    def test_native_delegation_links_do_not_create_managed_runs(self):
        link = ("session", "link", "--host", "other", "--native-id")
        parent = self.command(*link, "parent")["session"]["id"]
        lead = self.command(*link, "lead", "--parent", parent)["session"]["id"]
        leaf = self.command(*link, "leaf")["session"]["id"]
        for _ in range(2):
            self.command(*link, "leaf", "--parent", lead)
        self.command(*link, "parent", "--parent", leaf, error="invalid_parent")
        self.command(*link, "leaf", "--parent", parent, error="conflict")
        self.command("--work", "feature", *link, "wrong", "--parent", parent, error="not_found")
        self.assertEqual(len(self.command("session", "list")["items"]), 3)
        item = self.command("session", "show", lead)
        self.assertEqual((item["parent"], item["children"]), (parent, [leaf]))
        self.assertEqual(self.command("run", "list")["runs"], [])
        record = (
            "telemetry",
            "record",
            leaf,
            "--event-id",
            "turn",
            "--model",
            "other/model",
            "--output-tokens",
            "23",
        )
        self.command(*record, "--effort", "light")
        self.command(*record, "--effort", "deep", error="conflict")
        summary = self.command("telemetry", "summary")
        self.assertEqual(summary["attempts"]["count"], 0)
        (choice,) = summary["turn_selections"]
        self.assertEqual(
            (choice["host"], choice["model"], choice["effort"]), ("other", "other/model", "light")
        )
        self.assertEqual(choice["output_tokens"]["total"], 23)

    def test_hooks_only_collect_explicitly_linked_metadata(self):
        start = {"hook_event_name": "SessionStart", "session_id": "a-1", "cwd": str(self.root)}
        tool = {
            **start,
            "hook_event_name": "PostToolUse",
            "tool_name": "Read",
            "tool_use_id": "call-1",
            "tool_input": {"path": "DO-NOT-COPY"},
            "tool_response": {"body": "DO-NOT-COPY"},
            "transcript_path": "DO-NOT-COPY",
        }
        self.hook(start)
        self.assertEqual(self.hook(tool), {})
        self.assertEqual(self.command("session", "list")["items"], [])
        self.hook(start, HARNESS_ENVIRONMENT="app")
        self.hook(tool, HARNESS_ENVIRONMENT="another")
        self.hook(tool, HARNESS_MACHINE="another")
        self.assertEqual(self.command("telemetry", "summary")["tools"], [])
        self.assertEqual(self.hook(tool), {})
        self.hook(tool)
        self.hook(dict(tool, tool_use_id="call-2", duration_ms=18))
        self.hook(
            dict(
                tool,
                hook_event_name="PostToolUseFailure",
                tool_use_id="call-2",
                error="DO-NOT-COPY",
            )
        )
        self.hook(dict(tool, tool_use_id=[], duration_ms=False))
        summary = self.command("telemetry", "summary")
        self.assertEqual(summary["sessions"], 1)
        self.assertEqual(
            summary["tools"],
            [
                dict(
                    tool="Read",
                    calls=2,
                    failures=1,
                    unknown_outcomes=1,
                    timed_calls=1,
                    total_ms=18,
                    max_ms=18,
                )
            ],
        )
        with sqlite3.connect(self.root / "state.sqlite") as db:
            self.assertNotIn("DO-NOT-COPY", "\n".join(db.iterdump()))

    def test_manual_metrics_keep_partial_coverage_and_reject_duplicate_rewrites(self):
        key = self.command("session", "link", "--host", "other", "--native-id", "thread")[
            "session"
        ]["id"]
        record = "telemetry", "record", key
        turn = *record, "--event-id", "turn-1", "--input-tokens", "9", "--cost-usd", "0"
        self.assertTrue(self.command(*turn)["created"])
        self.assertFalse(self.command(*turn)["created"])
        self.command(*turn, "--outcome", "failure", error="conflict")
        self.command(*record, "--outcome", "failure", "--duration-ms", "2")
        self.command(*record, "--tool", "tests", "--duration-ms", "0")
        for option, value in (
            ("--duration-ms", "-1"),
            ("--cost-usd", "nan"),
            ("--tool", "run arg"),
        ):
            self.command(*record, option, value, error="invalid_event")
        report = self.command("telemetry", "summary", "--session", key)
        self.assertEqual(report["tools"][0]["timed_calls"], 1)
        turns = report["turns"]
        self.assertEqual((turns["count"], turns["failures"]), (2, 1))
        self.assertEqual(turns["input_tokens"], {"total": 9, "samples": 1})
        self.assertEqual(turns["output_tokens"], {"total": None, "samples": 0})
        self.assertEqual(turns["cost_usd"], {"total": 0, "samples": 1})

    def test_existing_database_keeps_legacy_runs_after_first_link(self):
        legacy = self.base / "legacy"
        legacy.mkdir()
        with sqlite3.connect(legacy / "state.sqlite") as db:
            db.executescript("""
                CREATE TABLE runs(id TEXT PRIMARY KEY, environment TEXT, work TEXT, kind TEXT,
                                  state TEXT, created REAL, deadline REAL, reason TEXT);
                INSERT INTO runs VALUES('old','app',NULL,'task','accepted',0,10,NULL);
                PRAGMA user_version=1;
            """)
        self.env["HARNESS_ROOT"] = str(legacy)
        self.command("environment", "ensure", "app")
        self.command("session", "link", "--host", "codex", "--native-id", "first")
        self.command("setup")
        self.assertEqual(len(self.command("session", "list")["items"]), 1)
        self.assertEqual(self.command("run", "list")["runs"][0]["id"], "old")

    def test_managed_hosts_respect_persistence_and_keep_attempt_usage(self):
        for provider in ("codex", "claude"):
            for ephemeral in (False, True):
                with self.subTest(provider=provider, ephemeral=ephemeral):
                    run = self.start(provider=provider, ephemeral=ephemeral)
                    state = self.wait(run, lambda s: s["state"] == "waiting")
                    attempt = state["attempts"][0]
                    key = attempt["session_id"]
                    if ephemeral:
                        self.assertIsNone(key)
                    else:
                        linked = self.command("--work", "feature", "session", "show", key)
                        self.assertEqual(linked["attempts"][0]["id"], attempt["id"])
                        self.assertEqual(
                            linked["session"]["native_id"], provider + "-" + attempt["id"]
                        )
                        report = self.command("telemetry", "summary", "--session", key)
                        self.assertEqual(
                            report["attempts"]["input_tokens"], {"total": 10, "samples": 1}
                        )
                    self.call("run", "stop", run)
        summary = self.command("telemetry", "summary")
        self.assertEqual(summary["sessions"], 2)
        self.assertEqual(summary["attempts"]["count"], 4)
        self.assertEqual(summary["attempts"]["linked"], 2)
        self.assertEqual(summary["attempts"]["duration_ms"]["samples"], 4)
        self.assertEqual(summary["attempts"]["output_tokens"], {"total": 20, "samples": 4})
        selections = summary["selections"]
        self.assertEqual([s["provider"] for s in selections], ["claude", "codex"])
        for item in selections:
            self.assertEqual((item["model"], item["effort"]), ("fixture-model", "medium"))
            self.assertEqual((item["count"], item["linked"]), (2, 1))
            self.assertEqual(item["input_tokens"], {"total": 20, "samples": 2})

    def test_managed_hooks_bind_only_to_the_running_owner(self):
        run = self.start(provider="claude", mode="sleep")
        state = self.wait(run, lambda s: s["attempts"] and s["attempts"][0]["state"] == "running")
        attempt = state["attempts"][0]
        actor = attempt["participant_id"]
        tokens = json.loads((self.root / ".runtime" / run / "credentials.json").read_text())
        managed = dict(HARNESS_RUN=run, HARNESS_ACTOR=actor, HARNESS_ACTOR_TOKEN=tokens[actor])
        start = {"hook_event_name": "SessionStart", "session_id": "claude-" + attempt["id"]}
        self.hook(start, **managed)
        managed["HARNESS_ATTEMPT"] = attempt["id"]
        self.hook(dict(start, session_id="native-helper", agent_id="child"), **managed)
        self.assertEqual(self.command("session", "list")["items"], [])
        self.hook(start, **managed)
        self.hook(dict(start, session_id="unrelated"), **managed)
        tool = dict(start, hook_event_name="PostToolUse", tool_name="Read", tool_use_id="call")
        self.hook(tool, HARNESS_MACHINE="other", **managed)
        self.assertEqual(self.command("telemetry", "summary")["tools"], [])
        self.hook(tool, **managed)
        self.assertEqual(self.command("telemetry", "summary")["tools"][0]["calls"], 1)
        items = self.command("session", "list")["items"]
        self.assertEqual([item["native_id"] for item in items], [start["session_id"]])
        denied = self.call("session", "list", ok=False, env=dict(self.env, **managed))
        self.assertEqual(denied["code"], "scope_denied")

    def test_observation_failure_does_not_lose_execution_result(self):
        with sqlite3.connect(self.root / "state.sqlite") as db:
            db.executescript("""
                CREATE TRIGGER unavailable BEFORE INSERT ON session_attempts
                BEGIN SELECT RAISE(ABORT, 'could not link session'); END;
            """)
        run = self.start()
        state = self.wait(run, lambda s: s["state"] == "waiting")
        self.assertEqual(state["attempts"][0]["state"], "complete")
        self.assertIsNone(state["attempts"][0]["session_id"])
        self.assertEqual(self.command("session", "list")["items"], [])
