"""Activity summaries over observed facts, with missing measurements left unknown."""

from __future__ import annotations

import json
import re
import time
import uuid
from collections import Counter, defaultdict

from .errors import require


def register(groups):
    commands = groups.add_parser("telemetry", help="Record and summarize local activity")
    operations = commands.add_subparsers(dest="op", required=True)
    record = operations.add_parser("record", help="Add one measured turn or tool call")
    record.add_argument("session")
    record.add_argument("--event-id", help="Stable ID within this session for safe replays")
    record.add_argument("--tool", help="Name only. Omit for a turn measurement.")
    record.add_argument("--outcome", choices=("success", "failure", "unknown"), default="unknown")
    record.add_argument("--duration-ms", type=float)
    record.add_argument("--input-tokens", type=int)
    record.add_argument("--output-tokens", type=int)
    record.add_argument("--cost-usd", type=float)
    record.add_argument("--model", help="Observed native model for this turn")
    record.add_argument("--effort", help="Observed reasoning effort for this turn")
    operations.add_parser("summary", help="Inspect scope totals and coverage").add_argument(
        "--session"
    )


def _number(value):
    return type(value) in (float, int) and 0 <= value <= 2**53 - 1


def _insert(
    db,
    session,
    event_id,
    source,
    tool,
    outcome,
    duration,
    inputs=None,
    outputs=None,
    cost=None,
    model=None,
    effort=None,
):
    values = (source, tool, outcome, duration, inputs, outputs, cost, model, effort)
    cursor = db.execute(
        "INSERT INTO session_events(session_id,event_id,created,source,tool,outcome,duration_ms,"
        "input_tokens,output_tokens,cost_usd,model,effort) VALUES(?,?,?,?,?,?,?,?,?,?,?,?) "
        "ON CONFLICT(session_id,event_id) DO NOTHING",
        (session, event_id, time.time(), *values),
    )
    if not cursor.rowcount:
        if source == "hook":
            # A failure notification can follow a generic completion for the same tool call.
            if outcome == "failure":
                db.execute(
                    "UPDATE session_events SET outcome='failure',duration_ms=COALESCE(duration_ms,?) "
                    "WHERE session_id=? AND event_id=? AND source='hook' AND tool=?",
                    (duration, session, event_id, tool),
                )
        else:
            row = db.execute(
                "SELECT source,tool,outcome,duration_ms,input_tokens,output_tokens,cost_usd,model,effort "
                "FROM session_events WHERE session_id=? AND event_id=?",
                (session, event_id),
            ).fetchone()
            require(
                tuple(row) == values, "conflict", "This event ID identifies another observation."
            )
    return {"session": session, "event_id": event_id, "created": bool(cursor.rowcount)}


def record(db, args):
    event_id = args.event_id if args.event_id is not None else uuid.uuid4().hex
    usage = args.input_tokens, args.output_tokens, args.cost_usd
    require(
        is_identifier(event_id) and (args.tool is None or is_identifier(args.tool)),
        "invalid_event",
        "Use only a tool name and event identifier. Omit arguments and output.",
    )
    require(
        all(v is None or _number(v) for v in (*usage, args.duration_ms)),
        "invalid_event",
        "Measurements must be finite, nonnegative and within the supported numeric range.",
    )
    require(
        all(
            v is None or re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}", v)
            for v in (args.model, args.effort)
        ),
        "invalid_event",
        "Record model and effort identifiers only.",
    )
    if args.tool:
        require(
            all(v is None for v in (*usage, args.model, args.effort)),
            "invalid_event",
            "Record usage per turn, separately from tool calls.",
        )
    else:
        require(
            args.outcome != "unknown" or any(v is not None for v in (*usage, args.duration_ms)),
            "invalid_event",
            "Provide a tool or a turn measurement.",
        )
    return _insert(
        db,
        args.session,
        event_id,
        "manual",
        args.tool,
        args.outcome,
        args.duration_ms,
        *usage,
        args.model,
        args.effort,
    )


def is_identifier(value):
    return isinstance(value, str) and bool(
        re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9._:+-]{0,255}", value)
    )


def observe_tool(db, session, payload):
    name, key = payload.get("tool_name"), payload.get("tool_use_id")
    if not is_identifier(name) or not is_identifier(key):
        return
    outcome = "unknown"
    response = payload.get("tool_response")
    if payload["hook_event_name"] == "PostToolUseFailure":
        outcome = "failure"
    elif isinstance(response, dict):
        failed = response.get("isError", response.get("is_error"))
        if isinstance(failed, bool):
            outcome = "failure" if failed else "success"
    duration = payload.get("duration_ms")
    _insert(db, session, key, "hook", name, outcome, duration if _number(duration) else None)


class _Stats:
    def __init__(self):
        self.counts = Counter()
        self.totals = {}
        self.coverage = Counter()

    def add(self, outcome, usage, linked=False):
        self.counts[outcome] += 1
        self.counts["count"] += 1
        self.counts["linked"] += linked
        for key in ("input_tokens", "output_tokens", "cost_usd", "duration_ms"):
            value = usage.get(key)
            if _number(value) and (not key.endswith("_tokens") or isinstance(value, int)):
                self.coverage[key] += 1
                self.totals[key] = self.totals.get(key, 0) + value

    def report(self, managed=True):
        return {
            "count": self.counts["count"],
            "failures": self.counts["failed" if managed else "failure"],
            **(
                {"linked": self.counts["linked"], "interrupted": self.counts["interrupted"]}
                if managed
                else {"unknown_outcomes": self.counts["unknown"]}
            ),
            **{
                key: {"total": self.totals.get(key), "samples": self.coverage[key]}
                for key in ("duration_ms", "input_tokens", "output_tokens", "cost_usd")
            },
        }


def _ranked(selections, managed):
    ranked = sorted(selections, key=lambda key: (-selections[key].counts["count"], str(key)))
    return [
        {
            "provider" if managed else "host": key[0],
            "model": key[1],
            "effort": key[2],
            **selections[key].report(managed),
        }
        for key in ranked[:100]
    ]


def _attempts(rows):
    totals = _Stats()
    selections = defaultdict(_Stats)
    for row in rows:
        profile = json.loads(row["profile_json"])
        key = tuple(profile.get(field) for field in ("provider", "model", "effort"))
        usage = json.loads(row["usage_json"] or "null")
        if not isinstance(usage, dict):
            usage = {}
        usage["duration_ms"] = None
        if row["started"] is not None and row["ended"] is not None:
            usage["duration_ms"] = (row["ended"] - row["started"]) * 1000
        for stats in (totals, selections[key]):
            stats.add(row["state"], usage, linked=bool(row["session_id"]))
    return {
        "attempts": totals.report(),
        "selections": _ranked(selections, True),
        "selections_truncated": len(selections) > 100,
    }


def summary(db, env, work, session):
    key = session["id"] if session else None
    params = env, work, work, key, key
    scope = "s.environment=? AND (? IS NULL OR s.work=?) AND (? IS NULL OR s.id=?)"
    count = db.execute(f"SELECT COUNT(*) FROM sessions s WHERE {scope}", params).fetchone()[0]
    attempts = db.execute(
        "SELECT a.state,a.started,a.ended,a.usage_json,l.session_id,p.profile_json FROM attempts a "
        "JOIN participants p ON p.id=a.participant_id "
        "JOIN runs r ON r.id=a.run_id LEFT JOIN session_attempts l ON l.attempt_id=a.id "
        "WHERE r.environment=? AND (? IS NULL OR r.work=?) AND (? IS NULL OR l.session_id=?)",
        params,
    )
    events = f"FROM session_events e JOIN sessions s ON e.session_id=s.id WHERE {scope}"
    turns = _Stats()
    native = defaultdict(_Stats)
    for row in db.execute(f"SELECT s.host,e.* {events} AND e.tool IS NULL", params):
        for stats in (turns, native[row["host"], row["model"], row["effort"]]):
            stats.add(row["outcome"], dict(row))
    tools = db.execute(
        "SELECT e.tool,COUNT(*) AS calls,SUM(e.outcome='failure') AS failures,"
        "SUM(e.outcome='unknown') AS unknown_outcomes, COUNT(e.duration_ms) AS timed_calls,"
        f"SUM(e.duration_ms) AS total_ms,MAX(e.duration_ms) AS max_ms {events} "
        "AND e.tool IS NOT NULL GROUP BY e.tool ORDER BY total_ms DESC,calls DESC,e.tool LIMIT 101",
        params,
    ).fetchall()
    return {
        "sessions": count,
        **_attempts(attempts),
        "turns": turns.report(managed=False),
        "turn_selections": _ranked(native, False),
        "turn_selections_truncated": len(native) > 100,
        "tools": [dict(row) for row in tools[:100]],
        "tools_truncated": len(tools) > 100,
    }
