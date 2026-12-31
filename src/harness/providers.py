"""Small CLI adapters; model decisions remain outside the adapter."""

from __future__ import annotations

import json
import os
import shlex
import shutil
import sys
from datetime import datetime, timezone

from .access import Actor
from .database import connect
from .delegation import visible
from .errors import require
from .runs import PACKAGE_ROOT


def command(home, participant, *, persist):
    settings = json.loads(participant["profile_json"])
    provider = settings["provider"]
    binary = shutil.which(provider)
    require(
        binary is not None,
        "provider_missing",
        f"The {provider} CLI is not installed.",
        "Install and authenticate the provider CLI, then run harness doctor.",
    )
    if provider == "codex":
        return [
            binary,
            "--no-daemon",
            "-a",
            "never",
            "exec",
            "--json",
            *([] if persist else ["--ephemeral"]),
            "--skip-git-repo-check",
            "--color",
            "never",
            "--sandbox",
            "danger-full-access",
            "--add-dir",
            str(home.path),
            "-C",
            participant["cwd"],
            "-m",
            settings["model"],
            "-c",
            "model_reasoning_effort=" + json.dumps(settings["effort"]),
            "-c",
            "memories.generate_memories=false",
            "-c",
            "memories.use_memories=false",
            "-",
        ]
    host_settings = {"autoMemoryEnabled": False, "attribution": {"commit": "", "pr": ""}}
    return [
        binary,
        "-p",
        "--output-format",
        "stream-json",
        "--verbose",
        *([] if persist else ["--no-session-persistence"]),
        "--model",
        settings["model"],
        "--effort",
        settings["effort"],
        "--add-dir",
        str(home.path),
        "--plugin-dir",
        str(PACKAGE_ROOT),
        "--settings",
        json.dumps(host_settings),
        "--dangerously-skip-permissions",
        "--permission-prompts",
        "none",
    ]


def environment(home, run, participant, token, attempt_id):
    values = dict(os.environ)
    values.update(
        HARNESS_ROOT=str(home.path),
        HARNESS_RUN=run["id"],
        HARNESS_ACTOR=participant["id"],
        HARNESS_ATTEMPT=attempt_id,
        HARNESS_ACTOR_TOKEN=token,
        HARNESS_ENVIRONMENT=run["environment"],
        HARNESS_WORK=run["work"] or "",
        HARNESS_PYTHON=sys.executable,
        PYTHONUNBUFFERED="1",
    )
    return values


def prompt(home, run, participant, attempt):
    cli = shlex.quote(str(PACKAGE_ROOT / "bin" / "harness"))
    role = participant["role"]
    base = (PACKAGE_ROOT / "instructions" / "global.md").read_text()
    assigned = json.loads(participant["context_json"])
    settings = json.loads(participant["profile_json"])
    actor = Actor(participant, run)
    with connect(home) as db:
        siblings = [
            p
            for p in db.execute(
                "SELECT id,role,state,module,parent_id FROM participants WHERE run_id=? ORDER BY id",
                (run["id"],),
            )
            if p["id"] != actor.id and visible(actor, p)
        ]
        previous = db.execute(
            "SELECT id FROM attempts WHERE participant_id=? AND ended IS NOT NULL ORDER BY created DESC LIMIT 1",
            (actor.id,),
        ).fetchone()
        correction = db.execute(
            "SELECT event,reason FROM decisions WHERE run_id=? AND target=? AND event IN "
            "('request_changes','retry','revise') ORDER BY revision DESC LIMIT 1",
            (run["id"], actor.id),
        ).fetchone()
    deadline = datetime.fromtimestamp(attempt["deadline"], timezone.utc).isoformat()
    lines = [
        base,
        "\n# Assigned execution",
        f"Run {run['id']} | participant {actor.id} | role {role} | module {participant['module']}",
        f"Environment {run['environment']} | work {run['work'] or '(none)'} | attempt deadline {deadline}",
        f"Use {cli} --json run status {run['id']} for current assignments and remaining shared limits.",
        "Use the same CLI for records, messages and managed decisions. Preserve the runtime identity. "
        "Read assigned records selectively with record read and ask the owner for missing context.",
        "Finish or stop native assistance before yielding. A managed handoff cannot carry native processes across turns.",
        "Context references\n" + ("\n".join(assigned) or "No additional records assigned."),
        "\n## Brief\n" + participant["prompt"],
    ]
    if participant["parent_id"]:
        lines.append(
            f"Report to {participant['parent_id']}. Keep responsibility for the assigned outcome."
        )
    if previous:
        lines.append(
            f"Continue from your last turn with run result {run['id']} {actor.id} --attempt {previous['id']}. "
            "Check current results before repeating any action."
        )
    if correction and (role == "coordinator" or participant["parent_id"]):
        heading = "Integration correction" if role == "coordinator" else "Owner follow-up"
        lines.append(f"\n## {heading}\n{correction['reason']}")
    if settings.get("inputs"):
        lines.append(
            "Shared completed inputs, available with run result "
            + run["id"]
            + " ID\n"
            + "\n".join(settings["inputs"])
        )
    children = [p for p in siblings if p["parent_id"] == actor.id]
    if children:
        lines += [
            "Review your direct results with run result before synthesizing evidence. "
            "Use run revise to return corrections, run retry for a failed or interrupted assignment "
            "when something has changed, or run dismiss for a failed optional investigation. "
            "Each takes RUN_ID PARTICIPANT_ID --reason TEXT.",
            "\n".join(f"{p['id']} ({p['role']}, {p['state']})" for p in children[:24]),
        ]
    if settings.get("read_only"):
        lines.append(
            "This assignment is read-only. Keep application files and Harness knowledge unchanged; return findings or send them to the parent."
        )
    if role != "helper":
        lines.append(
            f"Own the synthesis. Before delegating, read {PACKAGE_ROOT / 'skills/orchestrate/SKILL.md'} "
            "and its model-selection reference. Prefer capable native tools. When this run must supervise "
            "the handoff, use run spawn RUN_ID --title LABEL --provider PROVIDER --model MODEL --effort EFFORT "
            "--reason WHY --text BRIEF. Add --lead for an owner who can delegate, --optional for a supplementary "
            "leaf or --after ID for each completed input. Assign independent work together, then finish this turn "
            "with a checkpoint. The runtime returns control when the group settles. Also yield after retry or revise."
        )
    else:
        lines.append(
            "This leaf cannot delegate. Return findings and any missing decision to its owner."
        )
    if role in ("coordinator", "integration"):
        role_doc = PACKAGE_ROOT / "skills" / "orchestrate" / "references" / f"{run['kind']}.md"
        if role_doc.exists():
            lines.append(role_doc.read_text())
        lines += [
            "\n## Operational decisions",
            "Other participants in your scope:\n"
            + "\n".join(
                f"{p['id']} ({p['role']}, {p['state']})" for p in siblings if not p["parent_id"]
            ),
            "Inspect worker results with run result. A process exit is evidence, not acceptance.",
            f"Record decisions with {cli} --json run decide {run['id']} --event EVENT --reason-file FILE --revision CURRENT_REVISION.",
            "For delegate or request_changes include --to WORKER_ID and grant only necessary --context RECORD references.",
            "Use accept only after the assigned acceptance criteria hold; use fail when the requested outcome cannot be achieved within the remaining limits.",
            "After delegating, end this turn. The configured graph returns control after worker results; do not poll indefinitely.",
        ]
        if role == "integration":
            lines.append(
                "You own the final integration review. Verify cross-module contracts and combined behavior before accepting the execution. Use request_changes with --to MODULE_COORDINATOR_ID to reopen an accepted module, then end this turn. The graph returns control after renewed module acceptance; budgets and worker rounds remain unchanged."
            )
    else:
        lines += [
            "Return a useful free-form result with relevant evidence and remaining problems. You do not accept your own work.",
            "Return a synthesis to your direct owner or the supervising operator. Keep this execution as the root.",
        ]
    lines.append(
        "Pending messages are available through message inbox. Read and acknowledge relevant messages explicitly. Stop when cancelled or limits are exhausted."
    )
    return "\n\n".join(lines)


def output(text):
    """Extract provider transport envelopes without requiring a model output schema."""
    messages, usage = [], None
    recognized = False
    for line in text.splitlines():
        try:
            event = json.loads(line)
        except (ValueError, RecursionError):
            continue
        if not isinstance(event, dict):
            continue
        item = event.get("item", {})
        if (
            event.get("type") == "item.completed"
            and isinstance(item, dict)
            and item.get("type") == "agent_message"
            and isinstance(item.get("text"), str)
        ):
            recognized = True
            messages.append(item.get("text", ""))
        if event.get("type") in ("turn.completed", "result"):
            reported = event.get("usage")
            usage = reported if isinstance(reported, dict) else None
        if event.get("type") == "result":
            recognized = True
            if isinstance(event.get("result"), str):
                messages.append(event["result"])
            if type(event.get("total_cost_usd")) in (int, float):
                usage = dict(usage or {}, cost_usd=event["total_cost_usd"])
    return ("\n\n".join(messages) if recognized else text), usage
