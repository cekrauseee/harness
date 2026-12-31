"""Exercise cognitive handoffs through actual CLI boundaries with inert providers."""

from test_contracts import CliCase


class Delegation(CliCase):
    def test_deadline_notice_can_yield_a_checkpoint_and_stays_with_its_attempt(self):
        self.limits(seconds=30, attempt_seconds=6, max_attempts=2)
        key = self.start("cooperate")
        state = self.wait(key, lambda s: s["state"] == "waiting")
        (attempt,) = state["attempts"]
        self.assertEqual(attempt["state"], "complete")
        self.assertLess(attempt["warned_at"], attempt["ended"])
        self.assertIn(attempt["id"], (self.project / "checkpoint").read_text())
        self.call("run", "resume", key, "--reason", "Continue from checkpoint.")
        state = self.wait(key, lambda s: s["state"] == "waiting")
        self.assertEqual([a["state"] for a in state["attempts"]], ["complete", "complete"])
        self.assertIsNone(state["attempts"][1]["warned_at"])

    def test_nested_owners_share_results_and_return_for_synthesis(self):
        self.limits(seconds=60, attempt_seconds=10, max_attempts=11, concurrency=2)
        key = self.start("assign")
        state = self.wait(key, lambda s: s["state"] == "waiting", timeout=30)
        jobs = {p.get("title"): p for p in state["participants"]}
        self.assertEqual(len(state["attempts"]), 11, state)
        self.assertEqual(state["budget"]["remaining_launches"], 0)
        self.assertEqual(state["budget"]["retries"], 0)
        self.assertEqual(jobs["extra"]["state"], "dismissed")
        self.assertEqual(jobs["analysis"]["role"], "lead")
        self.assertEqual(jobs["compare"]["after"], [jobs["inspect"]["id"]])
        self.assertTrue((self.project / "lead-revised").exists())
        handoff = next(
            a for a in state["attempts"] if a["participant_id"] == jobs["analysis"]["id"]
        )
        session = self.call("--environment", "app", "session", "show", handoff["session_id"])
        self.assertEqual(session["parent"], state["attempts"][0]["session_id"])
        self.assertEqual(len(session["children"]), 2)
        for name in ("inspect", "verify", "compare"):
            self.assertEqual(jobs[name]["parent_id"], jobs["analysis"]["id"])
            self.assertEqual(jobs[name]["selection"]["effort"], "low")
            self.assertTrue(jobs[name]["read_only"])
        self.assertEqual(
            [a["exit_code"] for a in state["attempts"] if a["state"] != "complete"], [7]
        )
        self.assertEqual(
            self.call(
                "run", "revise", key, jobs["inspect"]["id"], "--reason", "Skip the owner.", ok=False
            )["code"],
            "scope_denied",
        )
        self.call(
            "run",
            "decide",
            key,
            "--event",
            "accept",
            "--revision",
            str(state["revision"]),
            "--reason",
            "The required evidence is complete.",
        )

    def test_no_launch_without_capacity_to_return_to_owner(self):
        self.limits(max_attempts=2)
        key = self.start("assign-limit")
        state = self.wait(key, lambda s: s["state"] == "waiting")
        self.assertEqual([p["state"] for p in state["participants"]], ["complete"])
        self.assertEqual(state["budget"]["remaining_launches"], 1)

    def test_explicit_input_stays_fixed_when_both_assignments_are_revised(self):
        self.limits(seconds=45, attempt_seconds=8)
        key = self.start("assign-input")
        state = self.wait(key, lambda s: s["state"] == "waiting", timeout=25)
        self.assertEqual(len(state["attempts"]), 9)
        self.assertTrue(all(a["state"] == "complete" for a in state["attempts"]), state)
        self.assertEqual(
            (self.project / "original-attempt").read_text(), state["attempts"][1]["id"]
        )

    def test_retry_ceiling_cannot_be_waived_by_dismissing_required_work(self):
        self.limits(max_retries=0, max_attempts=6, concurrency=1)
        key = self.start("assign-retry")
        state = self.wait(key, lambda s: s["state"] == "waiting")
        self.assertEqual(state["budget"]["remaining_retries"], 0)
        self.assertEqual([a["exit_code"] for a in state["attempts"]], [0, 7, 0])
        self.assertEqual([p["state"] for p in state["participants"]], ["failed", "failed"])
        error = self.call(
            "run",
            "decide",
            key,
            "--event",
            "accept",
            "--revision",
            str(state["revision"]),
            "--reason",
            "Premature acceptance.",
            ok=False,
        )
        self.assertEqual(error["code"], "invalid_state")
