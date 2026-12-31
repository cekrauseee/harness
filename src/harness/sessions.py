"""Scoped references to host-owned sessions. Native history stays with its host."""

from __future__ import annotations

import json
import os
import sqlite3
import time
import uuid

from . import telemetry
from .access import operator_only
from .context import environment_id, work_id
from .database import connect, transaction
from .errors import HarnessError, require

SCHEMA = """
CREATE TABLE IF NOT EXISTS sessions (
 id TEXT PRIMARY KEY, environment TEXT NOT NULL, work TEXT,
 host TEXT NOT NULL, machine TEXT NOT NULL, native_id TEXT NOT NULL,
 created REAL NOT NULL, UNIQUE(host, machine, native_id)
);
CREATE INDEX IF NOT EXISTS sessions_scope ON sessions(environment, work, created);
CREATE TABLE IF NOT EXISTS session_attempts (
 attempt_id TEXT PRIMARY KEY REFERENCES attempts(id),
 session_id TEXT NOT NULL REFERENCES sessions(id)
);
CREATE INDEX IF NOT EXISTS session_attempts_session ON session_attempts(session_id);
CREATE TABLE IF NOT EXISTS session_parents (
 child TEXT PRIMARY KEY REFERENCES sessions(id), parent TEXT NOT NULL REFERENCES sessions(id)
);
CREATE INDEX IF NOT EXISTS session_children ON session_parents(parent);
CREATE TABLE IF NOT EXISTS session_events (
 session_id TEXT NOT NULL REFERENCES sessions(id), event_id TEXT NOT NULL, created REAL NOT NULL,
 source TEXT NOT NULL, tool TEXT, outcome TEXT NOT NULL, duration_ms REAL,
 input_tokens INTEGER, output_tokens INTEGER, cost_usd REAL, model TEXT, effort TEXT,
 PRIMARY KEY (session_id, event_id)
);
"""


def register(groups):
    session = groups.add_parser("session", help="Reference a native session").add_subparsers(
        dest="op", required=True
    )
    link = session.add_parser("link", help="Associate a host's session with this scope")
    link.add_argument("--host", required=True, help="Runtime identifier, e.g. claude or codex")
    link.add_argument("--machine", default=os.environ.get("HARNESS_MACHINE", "local"))
    link.add_argument("--native-id", required=True)
    link.add_argument("--parent", help="Session reference of the direct delegating owner")
    listing = session.add_parser("list", help="List recent native session references")
    listing.add_argument("--limit", type=int, default=20)
    listing.add_argument("--offset", type=int, default=0)
    session.add_parser("show", help="Inspect a reference and its managed attempts").add_argument(
        "id"
    )
    telemetry.register(groups)


def lookup(db, session_id, environment, work=None):
    row = db.execute(
        "SELECT * FROM sessions WHERE id=? AND environment=? AND (? IS NULL OR work=?)",
        (session_id, environment, work, work),
    ).fetchone()
    require(row is not None, "not_found", "Session not found in the selected scope.")
    return dict(row)


def _reference(db, host, machine, native_id):
    return db.execute(
        "SELECT * FROM sessions WHERE host=? AND machine=? AND native_id=?",
        (host, machine, native_id),
    ).fetchone()


def _link(db, env, work, host, machine, native_id):
    for value in (host, machine, native_id):
        require(
            telemetry.is_identifier(value),
            "invalid_session",
            "Use a host, machine alias and native ID of up to 256 identifier characters each.",
        )
    row = _reference(db, host, machine, native_id)
    if row is not None:
        if row["environment"] != env or row["work"] != work:
            return None, False
        return dict(row), False
    key = "s-" + uuid.uuid4().hex[:16]
    db.execute(
        "INSERT INTO sessions(id,environment,work,host,machine,native_id,created) VALUES(?,?,?,?,?,?,?)",
        (key, env, work, host, machine, native_id, time.time()),
    )
    return lookup(db, key, env, work), True


def _relate(db, child, parent_id):
    parent = lookup(db, parent_id, child["environment"], child["work"])
    require(parent["work"] == child["work"], "not_found", "Choose a parent in the same work scope.")
    existing = db.execute(
        "SELECT parent FROM session_parents WHERE child=?", (child["id"],)
    ).fetchone()
    if existing:
        require(existing["parent"] == parent_id, "conflict", "This session already has an owner.")
        return
    cycle = db.execute(
        """WITH RECURSIVE ancestors(id) AS (
               SELECT ? UNION SELECT p.parent FROM session_parents p JOIN ancestors a ON a.id=p.child
           ) SELECT 1 FROM ancestors WHERE id=?""",
        (parent_id, child["id"]),
    ).fetchone()
    require(not cycle, "invalid_parent", "A session cannot own itself or an ancestor.")
    db.execute("INSERT INTO session_parents(child,parent) VALUES(?,?)", (child["id"], parent_id))


def execute(args, home, actor):
    operator_only(actor)
    env = environment_id(home, args.environment)
    work = args.work or os.environ.get("HARNESS_WORK") or None
    if work:
        work_id(home, env, work)
    with connect(home) as db:
        if args.group == "telemetry":
            if args.op == "summary":
                db.execute("BEGIN")
            session = lookup(db, args.session, env, work) if args.session is not None else None
            if args.op == "summary":
                return telemetry.summary(db, env, work, session)
            return telemetry.record(db, args)
        if args.op == "link":
            with transaction(db):
                row, created = _link(db, env, work, args.host, args.machine, args.native_id)
                require(row is not None, "conflict", "This session belongs to another scope.")
                if args.parent is not None:
                    _relate(db, row, args.parent)
                return {"session": row, "created": created}
        if args.op == "show":
            row = lookup(db, args.id, env, work)
            attempts = db.execute(
                "SELECT a.id,a.run_id,a.participant_id,a.state FROM attempts a "
                "JOIN session_attempts s ON s.attempt_id=a.id WHERE s.session_id=? "
                "ORDER BY a.created DESC LIMIT 100",
                (row["id"],),
            )
            parent = db.execute(
                "SELECT parent FROM session_parents WHERE child=?", (row["id"],)
            ).fetchone()
            children = db.execute(
                "SELECT child FROM session_parents WHERE parent=? ORDER BY child LIMIT 101",
                (row["id"],),
            ).fetchall()
            return {
                "session": row,
                "attempts": [dict(a) for a in attempts],
                "parent": parent[0] if parent else None,
                "children": [c[0] for c in children[:100]],
                "children_truncated": len(children) > 100,
            }
        require(
            1 <= args.limit <= 100 and args.offset >= 0, "invalid_page", "Invalid session page."
        )
        rows = db.execute(
            "SELECT * FROM sessions WHERE environment=? AND (? IS NULL OR work=?) "
            "ORDER BY created DESC,id LIMIT ? OFFSET ?",
            (env, work, work, args.limit + 1, args.offset),
        ).fetchall()
        return {
            "items": [dict(row) for row in rows[: args.limit]],
            "next_offset": args.offset + args.limit if len(rows) > args.limit else None,
        }


def attach_attempt(db, attempt_id, provider, native_id):
    """Attach a managed attempt exactly once, even if both hooks and JSONL report it."""
    machine = os.environ.get("HARNESS_MACHINE", "local")
    if not all(telemetry.is_identifier(v) for v in (machine, provider, native_id)):
        return None
    prior = db.execute(
        "SELECT s.* FROM sessions s JOIN session_attempts sa ON sa.session_id=s.id "
        "WHERE sa.attempt_id=?",
        (attempt_id,),
    ).fetchone()
    if prior:
        if (prior["host"], prior["machine"], prior["native_id"]) == (provider, machine, native_id):
            return dict(prior)
        return None
    run = db.execute(
        "SELECT r.environment,r.work FROM attempts a JOIN runs r ON a.run_id=r.id WHERE a.id=?",
        (attempt_id,),
    ).fetchone()
    if not run:
        return None
    row, _ = _link(db, run["environment"], run["work"], provider, machine, native_id)
    if row:
        db.execute(
            "INSERT INTO session_attempts(attempt_id,session_id) VALUES(?,?)",
            (attempt_id, row["id"]),
        )
        # A child can start only after its owner yields. Link to that specific
        # turn, even when an earlier owner turn was the only one with history.
        owner = db.execute(
            """SELECT l.session_id FROM attempts child JOIN participants p ON p.id=child.participant_id
               JOIN attempts a ON a.participant_id=p.parent_id
               LEFT JOIN session_attempts l ON l.attempt_id=a.id
               WHERE child.id=? AND a.ended<=child.created ORDER BY a.created DESC LIMIT 1""",
            (attempt_id,),
        ).fetchone()
        if owner and owner["session_id"]:
            _relate(db, row, owner["session_id"])
    return row


def observe_attempt(db, attempt_id, provider, text):
    """Read only the provider's envelope ID. Missing observations leave the attempt intact."""
    for line in text.splitlines():
        try:
            event = json.loads(line)
        except (ValueError, RecursionError):
            continue
        if not isinstance(event, dict) or event.get("parent_tool_use_id"):
            continue
        kind = event.get("type")
        if provider == "codex" and kind == "thread.started":
            native_id = event.get("thread_id")
        elif provider == "claude" and (
            kind == "result" or (kind == "system" and event.get("subtype") == "init")
        ):
            native_id = event.get("session_id")
        else:
            continue
        if telemetry.is_identifier(native_id):
            # A failed association must not roll back the supervisor's terminal state.
            db.execute("SAVEPOINT observation")
            try:
                return attach_attempt(db, attempt_id, provider, native_id)
            except (HarnessError, sqlite3.Error):
                db.execute("ROLLBACK TO observation")
                return None
            finally:
                db.execute("RELEASE observation")
    return None


def observe_hook(home, actor, host, payload):
    """Associate a hook only with an explicit scope or an existing exact reference."""
    host = host or os.environ.get("HARNESS_HOST")
    native_id = payload.get("session_id")
    machine = os.environ.get("HARNESS_MACHINE", "local")
    if not all(telemetry.is_identifier(v) for v in (host, native_id, machine)):
        return None
    if actor:
        from .runs import persists_sessions

        if (
            not persists_sessions(actor.run)
            or payload.get("agent_id")
            or payload.get("parent_session_id")
            or json.loads(actor.participant["profile_json"])["provider"] != host
        ):
            return None
    if not (home.path / "state.sqlite").exists():
        return None
    event = payload["hook_event_name"]
    with connect(home) as db:
        if actor:
            attempt = os.environ.get("HARNESS_ATTEMPT")
            with transaction(db):
                if not db.execute(
                    "SELECT 1 FROM attempts WHERE id=? AND participant_id=? AND state='running'",
                    (attempt, actor.id),
                ).fetchone():
                    return None
                row = attach_attempt(db, attempt, host, native_id)
        else:
            env = os.environ.get("HARNESS_ENVIRONMENT")
            work = os.environ.get("HARNESS_WORK") or None
            row = _reference(db, host, machine, native_id)
            if row:
                if (env and env != row["environment"]) or (work and work != row["work"]):
                    return None
                environment_id(home, row["environment"])
                if row["work"]:
                    work_id(home, row["environment"], row["work"])
            elif env:
                environment_id(home, env)
                if work:
                    work_id(home, env, work)
                with transaction(db):
                    row, _ = _link(db, env, work, host, machine, native_id)
            elif event == "SessionStart":
                return (
                    f"Native session available. With the selected environment, use "
                    f"session link --host {host} --native-id {native_id} to reference it."
                )
        if row and event == "SessionStart" and not actor:
            return f"Harness session {row['id']} in environment {row['environment']}."
        if row and event != "SessionStart":
            telemetry.observe_tool(db, row["id"], payload)
    return None
