"""Agent-directed assignments inside one supervised execution."""

from __future__ import annotations

import json
import secrets
import time
import uuid

from . import selection
from .access import digest
from .context import record_path
from .database import connect, row_run, run_directory, transaction
from .errors import require
from .files import locked, read_json, write_json


def visible(actor, participant):
    """A branch receives its own children and any explicitly shared inputs."""
    if actor is None or actor.id == participant["id"] or participant["parent_id"] == actor.id:
        return True
    if actor.participant["parent_id"]:
        return participant["id"] in inputs(actor)
    return not participant["parent_id"] and (
        actor.participant["role"] == "integration"
        or participant["module"] == actor.participant["module"]
    )


def inputs(actor):
    if actor is None:
        return {}
    return json.loads(actor.participant["profile_json"]).get("inputs", {})


def budget(db, run):
    key = run["id"]
    limits = json.loads(run["limits_json"])
    launches = db.execute("SELECT COUNT(*) FROM attempts WHERE run_id=?", (key,)).fetchone()[0]
    retries = db.execute(
        "SELECT COUNT(*) FROM decisions WHERE run_id=? AND event='retry'", (key,)
    ).fetchone()[0]
    remaining = max(0, limits["max_attempts"] - launches)
    return {
        "remaining_seconds": max(0, int(run["deadline"] - time.time())),
        "remaining_launches": remaining,
        "retries": retries,
        "remaining_retries": min(
            remaining, max(0, limits.get("max_retries", limits["max_attempts"]) - retries)
        ),
    }


def _capacity(db, run, parent, retry=False):
    # Reserve room for the result and for each sleeping owner to synthesize it.
    available = budget(db, run)
    if retry:
        require(available["remaining_retries"] > 0, "budget_exhausted", "Retry limit reached.")
    pending = db.execute(
        "SELECT COUNT(*) FROM participants WHERE run_id=? "
        "AND (state IN ('ready','waiting') OR next_state='waiting')",
        (run["id"],),
    ).fetchone()[0]
    returning = parent["state"] not in ("ready", "waiting") and parent["next_state"] != "waiting"
    require(
        available["remaining_launches"] >= pending + 1 + int(returning),
        "budget_exhausted",
        "Insufficient remaining launches for this assignment and its owners to return.",
        "Keep the work local or return partial evidence within the remaining budget.",
    )


def _owner(db, run_id, parent_id, actor):
    run = row_run(db, run_id)
    require(run["state"] in ("active", "waiting"), "invalid_state", "Execution is not active.")
    require(run["deadline"] > time.time(), "budget_exhausted", "Execution deadline reached.")
    parent = db.execute(
        "SELECT * FROM participants WHERE id=? AND run_id=?", (parent_id, run_id)
    ).fetchone()
    require(
        parent is not None and (actor is None or actor.id == parent_id),
        "scope_denied",
        "Route this decision through the assignment's direct owner.",
    )
    require(
        parent["state"] != "accepted"
        and parent["next_state"] in (None, "waiting")
        and (actor is None or parent["state"] == "running"),
        "invalid_state",
        "The owner cannot delegate in its current state.",
    )
    return run, parent


def _record(db, run, parent, event, target, reason):
    revision = run["revision"] + 1
    db.execute("UPDATE runs SET state='active',revision=? WHERE id=?", (revision, run["id"]))
    db.execute(
        "INSERT INTO decisions(run_id,participant_id,event,target,reason,created,revision) "
        "VALUES(?,?,?,?,?,?,?)",
        (run["id"], parent["id"], event, target, reason, time.time(), revision),
    )
    if event != "dismiss":
        column = "next_state" if parent["state"] == "running" else "state"
        db.execute(f"UPDATE participants SET {column}='waiting' WHERE id=?", (parent["id"],))


def spawn(
    home,
    run_id,
    choice,
    prompt,
    actor,
    *,
    lead=False,
    optional=False,
    read_only=False,
    after=(),
    context=(),
    title=None,
):
    require(actor is not None, "invalid_identity", "Delegation needs a managed owner.")
    actor.check_run(run_id)
    require(actor.participant["role"] != "helper", "scope_denied", "A leaf cannot delegate.")
    require(0 < len(prompt.strip()) <= 16000, "invalid_prompt", "Provide a bounded brief.")
    require(title is None or 0 < len(title.strip()) <= 160, "invalid_title", "Use a short title.")
    require(not (lead and optional), "invalid_assignment", "Only a leaf can be optional.")
    require(len(context) <= 24, "invalid_context", "Choose at most 24 records.")
    for ref in context:
        require(record_path(home, ref, actor).is_file(), "not_found", f"Context not found: {ref}")
    role = "lead" if lead else "helper"
    key = f"{run_id}.{role}.{uuid.uuid4().hex[:8]}"
    token = secrets.token_urlsafe(32)
    with locked(home.path, f"credentials:{run_id}"), connect(home) as db, transaction(db):
        run, parent = _owner(db, run_id, actor.id, actor)
        _capacity(db, run, parent)
        shared = {}
        for source in dict.fromkeys(after):
            result = db.execute(
                """SELECT a.id FROM attempts a JOIN participants p ON a.participant_id=p.id
                   WHERE p.run_id=? AND p.parent_id=? AND p.id=? AND p.state='complete'
                     AND a.state='complete' ORDER BY a.created DESC LIMIT 1""",
                (run_id, actor.id, source),
            ).fetchone()
            require(
                result is not None,
                "invalid_dependency",
                "Share completed results from your own direct assignments.",
            )
            shared[source] = result["id"]
        settings = selection.settings(
            choice,
            json.loads(run["limits_json"])["attempt_seconds"],
            read_only or json.loads(parent["profile_json"]).get("read_only", False),
        )
        settings.update(optional=optional, inputs=shared, title=title)
        db.execute(
            "INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,"
            "token_hash,prompt,parent_id) VALUES(?,?,?,?,?,?,?,'ready',?,?,?)",
            (
                key,
                run_id,
                parent["module"],
                role,
                json.dumps(settings),
                json.dumps(context),
                parent["cwd"],
                digest(token),
                prompt.strip(),
                actor.id,
            ),
        )
        _record(db, run, parent, "spawn", key, choice["reason"])
        path = run_directory(home, run_id) / "credentials.json"
        credentials = read_json(path)
        credentials[key] = token
        write_json(path, credentials)
    return {"run": run_id, "participant": key, "role": role, "budget": "shared"}


def follow_up(home, run_id, participant_id, event, reason, actor=None):
    require(event in ("retry", "revise", "dismiss"), "invalid_decision", "Invalid follow-up.")
    require(0 < len(reason.strip()) <= 16000, "invalid_reason", "Explain this decision.")
    if actor:
        actor.check_run(run_id)
    with connect(home) as db, transaction(db):
        child = db.execute(
            "SELECT * FROM participants WHERE run_id=? AND id=? AND parent_id IS NOT NULL",
            (run_id, participant_id),
        ).fetchone()
        require(child is not None, "not_found", "Select an existing dynamic assignment.")
        run, parent = _owner(db, run_id, child["parent_id"], actor)
        if actor is None:
            require(
                parent["parent_id"] is None and (event == "retry" or run["kind"] == "task"),
                "scope_denied",
                "Route nested corrections through the lead who owns this assignment.",
            )
            require(parent["state"] != "running", "in_use", "The owner is still executing.")
            require(run["state"] == "waiting", "in_use", "Wait for the owner to yield.")
        if event == "revise":
            require(
                child["state"] == "complete", "invalid_state", "Review a completed result first."
            )
        else:
            require(
                child["state"] in ("failed", "interrupted"),
                "invalid_state",
                "Select a failed or interrupted assignment.",
            )
        require(
            not db.execute(
                "SELECT 1 FROM attempts WHERE participant_id=? AND state IN ('reserved','running','ambiguous')",
                (participant_id,),
            ).fetchone(),
            "recovery_required",
            "Inspect incomplete process cleanup first.",
        )
        if event == "dismiss":
            require(
                json.loads(child["profile_json"]).get("optional"),
                "scope_denied",
                "Only explicitly optional investigations can be dismissed.",
            )
            state = "dismissed"
            require(
                actor is not None, "scope_denied", "Only the owner can assess optional evidence."
            )
        else:
            _capacity(db, run, parent, retry=event == "retry")
            state = "ready"
        db.execute(
            "UPDATE participants SET state=?,next_state=NULL WHERE id=?", (state, participant_id)
        )
        _record(db, run, parent, event, participant_id, reason)
    return {"run": run_id, "participant": participant_id, "state": state, "budget": "original"}


def settled(db, owner_id):
    return not db.execute(
        "SELECT 1 FROM participants WHERE parent_id=? AND state NOT IN ('complete','dismissed')",
        (owner_id,),
    ).fetchone()


def return_result(db, participant, state):
    """Wake only the direct owner, once its last active branch has yielded."""
    owner = participant["parent_id"]
    if not owner:
        coordinator = db.execute(
            "SELECT id FROM participants WHERE run_id=? AND module=? AND role='coordinator'",
            (participant["run_id"], participant["module"]),
        ).fetchone()
        owner = coordinator["id"] if coordinator else None
    if owner:
        pending = db.execute(
            """SELECT 1 FROM participants p JOIN participants o ON o.run_id=p.run_id
               WHERE o.id=? AND p.state IN ('ready','running','waiting')
                 AND (p.parent_id=o.id OR
                     (o.role='coordinator' AND p.module=o.module AND p.role='worker')) LIMIT 1""",
            (owner,),
        ).fetchone()
        if not pending:
            db.execute(
                "UPDATE participants SET state='ready' WHERE id=? AND state='waiting'", (owner,)
            )
            db.execute(
                "UPDATE participants SET next_state='ready' WHERE id=? AND state='running' AND next_state='waiting'",
                (owner,),
            )
    db.execute(
        "INSERT INTO messages(id,run_id,sender,recipient,body,created) VALUES(?,?,?,?,?,?)",
        (
            "m-" + uuid.uuid4().hex[:16],
            participant["run_id"],
            participant["id"],
            owner or "operator",
            f"Result available for {participant['id']}: {state}. Review with run result before accepting.",
            time.time(),
        ),
    )
