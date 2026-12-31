#!/usr/bin/env python3
"""Deterministic provider transport fixture; never contacts a model."""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

# Validate the launch contract for every attempt, including graph participants,
# read-only helpers, retries, and resumed executions.
if os.path.basename(sys.argv[0]) == "codex":
    assert sys.argv[sys.argv.index("--sandbox") + 1] == "danger-full-access", sys.argv
    assert sys.argv[sys.argv.index("-a") + 1] == "never", sys.argv
else:
    assert "--dangerously-skip-permissions" in sys.argv, sys.argv
    assert "--permission-mode" not in sys.argv, sys.argv
    assert "--allowedTools" not in sys.argv, sys.argv
    assert sys.argv[sys.argv.index("--permission-prompts") + 1] == "none", sys.argv

mode = os.environ.get("HARNESS_FIXTURE_MODE", "graph")
provider = os.path.basename(sys.argv[0])
ephemeral = "--ephemeral" if provider == "codex" else "--no-session-persistence"
if ephemeral not in sys.argv:
    native_id = provider + "-" + os.environ["HARNESS_ATTEMPT"]
    event = (
        {"type": "thread.started", "thread_id": native_id}
        if provider == "codex"
        else {"type": "system", "subtype": "init", "session_id": native_id}
    )
    print(json.dumps(event), flush=True)
if mode == "no-stdin":
    time.sleep(90)
brief = sys.stdin.read()
if not brief:
    raise SystemExit(0)
cli = os.environ["HARNESS_FIXTURE_CLI"]
run = os.environ["HARNESS_RUN"]
actor = os.environ["HARNESS_ACTOR"]


def call(*args, success=True):
    result = subprocess.run([cli, "--json", *args], capture_output=True, text=True)
    value = json.loads(result.stdout)
    if success and not value["ok"]:
        raise RuntimeError(value)
    return value


def delegate(title, *extra, success=True):
    return call(
        "run",
        "spawn",
        run,
        "--provider",
        "claude",
        "--model",
        "fixture",
        "--effort",
        "medium" if "--lead" in extra else "low",
        "--reason",
        "This isolated check has explicit acceptance evidence.",
        "--title",
        title,
        "--text",
        "Work only on " + title,
        *extra,
        success=success,
    )


def assignments():
    state = call("run", "status", run)["data"]
    group = state["participants"]
    me = next(p for p in group if p["id"] == actor)
    children = {p["title"]: p for p in group if p["parent_id"] == actor}
    assert "attempt deadline" in brief
    if mode == "assign-limit":
        assert delegate("over budget", success=False)["error"]["code"] == "budget_exhausted"
        return
    if mode == "assign-input":
        if me["role"] == "helper":
            if me["title"] == "reader":
                (source,) = me["after"]
                (shared,) = [a for a in state["attempts"] if a["participant_id"] == source]
                result = call("run", "result", run, source)["data"]
                assert result["attempt"] == shared["id"]
                if "Owner follow-up" in brief:
                    assert result["attempt"] == Path("original-attempt").read_text()
                else:
                    Path("original-attempt").write_text(result["attempt"])
            return
        if not children:
            delegate("source")
        elif "reader" not in children:
            delegate("reader", "--after", children["source"]["id"])
        else:
            for name in ("source", "reader"):
                attempts = [
                    a for a in state["attempts"] if a["participant_id"] == children[name]["id"]
                ]
                if len(attempts) == 1:
                    call(
                        "run",
                        "revise",
                        run,
                        children[name]["id"],
                        "--reason",
                        "Confirm the initial observation.",
                    )
                    break
        return
    if me["role"] == "helper":
        if mode == "assign-retry" or me["optional"]:
            raise SystemExit(7)
        assert me["read_only"] and "This assignment is read-only" in brief
        assert delegate("recursive", success=False)["error"]["code"] == "scope_denied"
        if me["title"] == "compare":
            assert len(group) == 2 and len(me["after"]) == 1
            source = me["after"][0]
            assert source in brief
            assert (
                call("run", "result", run, source)["data"]["content"] == "Fixture result verified."
            )
        else:
            assert len(group) == 1
        return
    if mode == "assign-retry":
        if not children:
            delegate("required")
        else:
            for event, expected in (("dismiss", "scope_denied"), ("retry", "budget_exhausted")):
                denied = call(
                    "run",
                    event,
                    run,
                    children["required"]["id"],
                    "--reason",
                    "Check the limit.",
                    success=False,
                )
                assert denied["error"]["code"] == expected
        return
    if me["role"] == "lead":
        if not children:
            delegate("inspect")
            delegate("verify")
        elif "compare" not in children:
            assert all(p["state"] == "complete" for p in children.values())
            assert (
                delegate("invalid", "--after", actor, success=False)["error"]["code"]
                == "invalid_dependency"
            )
            delegate("compare", "--after", children["inspect"]["id"])
        else:
            assert children["compare"]["state"] == "complete"
            if "Owner follow-up" in brief:
                assert "Include adverse conditions." in brief
                Path("lead-revised").touch()
        return
    assert len(group) == 1 + len(children)
    if not children:
        delegate("analysis", "--lead", "--read-only")
        delegate("extra", "--optional")
    elif children["extra"]["state"] == "failed":
        assert children["analysis"]["state"] == "complete"
        assert children["analysis"]["id"] in brief
        call(
            "run",
            "dismiss",
            run,
            children["extra"]["id"],
            "--reason",
            "No required evidence depends on it.",
        )
        call(
            "run",
            "revise",
            run,
            children["analysis"]["id"],
            "--reason",
            "Include adverse conditions.",
        )
    else:
        assert Path("lead-revised").exists() and children["extra"]["state"] == "dismissed"
        previous = [a for a in state["attempts"] if a["participant_id"] == actor and a["ended"]][-1]
        assert previous["id"] in brief
        assert (
            call("run", "result", run, actor, "--attempt", previous["id"])["data"]["state"]
            == "complete"
        )


if mode in ("sleep", "orphan"):
    child = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(90)"])
    with open("child.pid", "w") as out:
        out.write(str(child.pid))
    if mode == "orphan":
        while not Path("release-provider").exists():
            time.sleep(0.02)
        raise SystemExit(0)
    time.sleep(90)
elif mode == "cooperate":
    # Simulate an active agent crossing a hook boundary near the deadline.
    checkpoint = Path("checkpoint")
    for _ in range(80):
        response = subprocess.check_output(
            [cli, "hook", "--host", provider],
            input=json.dumps({"hook_event_name": "PostToolUse"}),
            text=True,
        )
        context = json.loads(response).get("hookSpecificOutput", {}).get("additionalContext", "")
        if checkpoint.exists():
            assert "Deadline approaching" not in context
            break
        if "Deadline approaching" in context:
            checkpoint.write_text(context)
            break
        time.sleep(0.12)
elif mode == "fail":
    print("Fixture failure", flush=True)
    raise SystemExit(7)
elif mode == "effect":
    Path("executed_after_stop").write_text("Provider received a prompt.")
elif mode.startswith("assign"):
    assignments()
elif mode.startswith("graph"):
    for retry in range(8):
        state = call("run", "status", run)["data"]
        me = next(p for p in state["participants"] if p["id"] == actor)
        if me["role"] == "helper":
            if mode == "graph-helper-retry" and not Path("helper-attempted").exists():
                Path("helper-attempted").touch()
                raise SystemExit(7)
            time.sleep(1)
            break
        if me["role"] == "worker":
            if mode == "graph-resume" and not Path("allow-worker").exists():
                Path("worker-started").touch()
                time.sleep(90)
            # Exercise stale-snapshot handling deterministically in the race case.
            denied = call(
                "run",
                "decide",
                run,
                "--event",
                "accept",
                "--reason",
                "Worker cannot accept",
                "--revision",
                str(state["revision"] - (mode == "graph-race" and retry == 0)),
                success=False,
            )
            if denied.get("error", {}).get("code") == "conflict":
                continue
            assert denied.get("error", {}).get("code") == "scope_denied", denied
            break
        if me["role"] == "integration":
            worker = next(p for p in state["participants"] if p["role"] == "worker")
            coordinator = next(
                p
                for p in state["participants"]
                if p["role"] == "coordinator" and p["module"] == worker["module"]
            )
            if worker["rounds"] < 3:
                event, extra = "request_changes", ["--to", coordinator["id"]]
            elif mode in ("graph-helpers", "graph-helper-retry") and not any(
                p["role"] == "helper" for p in state["participants"]
            ):
                call(
                    "run",
                    "spawn",
                    run,
                    "--provider",
                    "claude",
                    "--model",
                    "fixture-helper",
                    "--effort",
                    "low",
                    "--reason",
                    "A bounded economical check with a clear fixture result.",
                    "--read-only",
                    "--text",
                    "Check the integrated result.",
                )
                state = call("run", "status", run)["data"]
                denied = call(
                    "run",
                    "decide",
                    run,
                    "--event",
                    "accept",
                    "--reason",
                    "Premature acceptance.",
                    "--revision",
                    str(state["revision"]),
                    success=False,
                )
                assert denied.get("error", {}).get("code") in ("invalid_state", "conflict"), denied
                break
            elif mode == "graph-helper-retry" and any(
                p["role"] == "helper" and p["state"] == "failed" for p in state["participants"]
            ):
                helper = next(
                    p
                    for p in state["participants"]
                    if p["role"] == "helper" and p["state"] == "failed"
                )
                call(
                    "run",
                    "retry",
                    run,
                    helper["id"],
                    "--reason",
                    "The fixture's transient failure is resolved.",
                )
                break
            else:
                event, extra = "accept", []
        else:
            worker = next(
                p
                for p in state["participants"]
                if p["role"] == "worker" and p["module"] == me["module"]
            )
            if worker["state"] == "idle":
                event, extra = "delegate", ["--to", worker["id"]]
            elif worker["state"] in ("failed", "interrupted"):
                event, extra = "request_changes", ["--to", worker["id"]]
            elif worker["state"] == "complete" and (
                worker["rounds"] == 1
                or (worker["rounds"] == 2 and "## Integration correction" in brief)
            ):
                event, extra = "request_changes", ["--to", worker["id"]]
            else:
                event, extra = "accept", []
        decision = call(
            "run",
            "decide",
            run,
            "--event",
            event,
            "--reason",
            "Implement and verify the assigned behavior.",
            "--revision",
            str(state["revision"]),
            *extra,
            success=False,
        )
        if decision["ok"]:
            if mode == "graph-race" and event == "delegate":
                time.sleep(2)
            break
        if decision["error"]["code"] != "conflict":
            raise RuntimeError(decision)
    else:
        raise RuntimeError("Fixture decision conflict did not resolve")

result_text = "Fixture result verified."
if mode == "selection":
    provider = os.path.basename(sys.argv[0])
    model = sys.argv[sys.argv.index("-m" if provider == "codex" else "--model") + 1]
    effort = (
        next(
            arg.split("=", 1)[1].strip('"')
            for arg in sys.argv
            if arg.startswith("model_reasoning_effort=")
        )
        if provider == "codex"
        else sys.argv[sys.argv.index("--effort") + 1]
    )
    result_text = json.dumps({"provider": provider, "model": model, "effort": effort})
if "claude" in os.path.basename(sys.argv[0]):
    print(
        json.dumps(
            {
                "type": "result",
                "result": result_text,
                "usage": {"input_tokens": 10, "output_tokens": 5},
            }
        ),
        flush=True,
    )
else:
    print(
        json.dumps(
            {
                "type": "item.completed",
                "item": {"type": "agent_message", "text": result_text},
            }
        ),
        flush=True,
    )
    print(
        json.dumps({"type": "turn.completed", "usage": {"input_tokens": 10, "output_tokens": 5}}),
        flush=True,
    )
