"""Pin behavioral scenarios, preserve human or agent judgments and compare like trials."""

from __future__ import annotations

import os
import time
import uuid
from itertools import islice
from pathlib import Path

from . import context
from .access import operator_only
from .errors import require
from .files import identifier, inside, locked, read_json, revision, write_json

CASES = Path(__file__).resolve().parents[2] / "skills" / "evaluate" / "cases"
OUTCOMES = ("pass", "fail", "inconclusive")


def register(groups):
    from .cli import pagination

    commands = groups.add_parser(
        "eval", help="Prepare behavioral trials and compare evidence-backed judgments"
    ).add_subparsers(dest="op", required=True)
    cases = commands.add_parser("cases", help="Find bundled and scoped scenarios")
    pagination(cases)
    p = commands.add_parser("prepare", help="Freeze a case and return only its scenario for replay")
    p.add_argument("case", help="A bundled scenario or a local case ID")
    p.add_argument("--variant", required=True, help="Version or change under test")
    p.add_argument("--conditions", required=True, help="Fixed host, model, effort and fixture")
    p = commands.add_parser("repeat", help="Reuse a frozen case and its original conditions")
    p.add_argument("trial")
    p.add_argument("--variant", help="Change only the variant under test")
    p = commands.add_parser("show", help="Inspect a frozen scenario, rubric and recorded evidence")
    p.add_argument("trial")
    p = commands.add_parser("record", help="Record one judgment after observing the trial")
    p.add_argument("trial")
    p.add_argument("--outcome", choices=OUTCOMES, required=True)
    p.add_argument("--evidence", required=True, help="Observed behavior and basis for the judgment")
    source = p.add_mutually_exclusive_group(required=True)
    source.add_argument("--source", help="Reference to the observation")
    source.add_argument("--session", help="Local ID of a linked session")
    p = commands.add_parser("list", help="Find trials, including those still awaiting a judgment")
    p.add_argument("--variant")
    pagination(p)
    p = commands.add_parser("compare", help="Group two variants by identical cases and conditions")
    p.add_argument("baseline")
    p.add_argument("candidate")
    pagination(p)


def _text(value, limit):
    require(
        0 < len(value.strip()) <= limit and "\x00" not in value,
        "invalid_evaluation",
        f"Provide nonempty evaluation text up to {limit} characters.",
    )
    return value.strip()


def _case(home, directory, name):
    # Keep the scoring key out of the prompt passed to the subject.
    identifier(name)
    bundled = CASES / f"{name}.md"
    if bundled.is_file():
        text = bundled.read_text()
        digest = revision(text.encode())
    else:
        record = context.read_record(home, f"{directory}/cases/{name}.md", limit=40000)
        require(record["next_offset"] is None, "invalid_case", "Limit cases to 40000 characters.")
        text, digest = record["content"], record["revision"]
    sections = text.replace("\r\n", "\n").split("\n## ")
    body = {}
    for section in sections[1:]:
        key, _, value = section.partition("\n")
        body[key.strip()] = value.strip()
    require(
        len(sections) == 4 and all(body.get(key) for key in ("Source", "Scenario", "Criteria")),
        "invalid_case",
        "Use one nonempty section each for ## Source, ## Scenario and ## Criteria.",
    )
    return {
        "case": name,
        "revision": digest,
        "source": body["Source"],
        "scenario": body["Scenario"],
        "criteria": body["Criteria"],
    }


def _read(home, directory, trial):
    path = inside(home.path, f"{directory}/{identifier(trial)}.json")
    require(path.is_file(), "not_found", "Trial not found in this scope.")
    data = read_json(path)
    require(
        isinstance(data, dict)
        and data.get("trial") == trial
        and all(
            isinstance(data.get(field), str)
            for field in (
                "case",
                "revision",
                "conditions",
                "variant",
                "scenario",
                "criteria",
                "source",
            )
        )
        and isinstance(data.get("created"), (float, int))
        and (
            "result" not in data
            or (isinstance(data["result"], dict) and data["result"].get("outcome") in OUTCOMES)
        ),
        "invalid_evaluation",
        "Invalid trial record.",
    )
    return data


def _trials(home, directory):
    for path in sorted(inside(home.path, directory).glob("*.json"), reverse=True):
        trial = _read(home, directory, path.stem)
        yield {
            key: trial[key]
            for key in ("trial", "case", "revision", "conditions", "variant", "created")
        } | {"outcome": trial.get("result", {}).get("outcome", "pending")}


def _summary(counts):
    decided = counts["pass"] + counts["fail"]
    return {**counts, "pass_rate": counts["pass"] / decided if decided else None}


def _compare(trials, baseline, candidate):
    require(baseline != candidate, "invalid_evaluation", "Choose two distinct variants.")
    groups = {}
    for trial in trials:
        variant = trial["variant"]
        if variant not in (baseline, candidate):
            continue
        key = trial["case"], trial["revision"], trial["conditions"]
        if key not in groups:
            groups[key] = {
                name: dict.fromkeys((*OUTCOMES, "pending"), 0) for name in (baseline, candidate)
            }
        groups[key][variant][trial["outcome"]] += 1
    for (case, digest, conditions), counts in sorted(groups.items()):
        before, after = _summary(counts[baseline]), _summary(counts[candidate])
        yield {
            "case": case,
            "revision": digest,
            "conditions": conditions,
            "baseline": before,
            "candidate": after,
            "comparable": before["pass_rate"] is not None and after["pass_rate"] is not None,
        }


def execute(args, home, actor):
    operator_only(actor)
    env = context.environment_id(home, args.environment)
    work = args.work or os.environ.get("HARNESS_WORK") or None
    scope = f"environments/{env}"
    if work:
        scope += f"/work/{context.work_id(home, env, work)}"
    directory = f"{scope}/evaluations"
    trials = f"{directory}/trials"

    if args.op in ("prepare", "repeat"):
        if args.op == "prepare":
            data = {
                **_case(home, directory, args.case),
                "variant": _text(args.variant, 160),
                "conditions": _text(args.conditions, 2000),
            }
        else:
            data = _read(home, trials, args.trial)
            data.pop("result", None)
            data["repeated_from"] = args.trial
            if args.variant is not None:
                data["variant"] = _text(args.variant, 160)
        trial = f"{time.time_ns()}-{uuid.uuid4().hex[:12]}"
        data.update(trial=trial, created=time.time())
        write_json(inside(home.path, f"{trials}/{trial}.json"), data)
        return {"trial": trial, "scenario": data["scenario"]}
    if args.op == "show":
        return _read(home, trials, args.trial)
    if args.op == "record":
        result = {
            "outcome": args.outcome,
            "evidence": _text(args.evidence, 4000),
            "recorded": time.time(),
        }
        if args.session is not None:
            from . import sessions
            from .database import connect

            with connect(home) as db:
                sessions.lookup(db, args.session, env, work)
            result["session"] = args.session
        else:
            result["source"] = _text(args.source, 1024)
        path = inside(home.path, f"{trials}/{identifier(args.trial)}.json")
        with locked(home.path, str(path)):
            data = _read(home, trials, args.trial)
            require("result" not in data, "conflict", "This trial already has a judgment.")
            write_json(path, {**data, "result": result})
        return {"trial": args.trial, "result": result}

    require(1 <= args.limit <= 100 and args.offset >= 0, "invalid_page", "Invalid page bounds.")
    rows = _trials(home, trials)
    if args.op == "cases":
        bundled = {p.stem for p in CASES.glob("*.md")}
        local = {
            p.stem
            for p in inside(home.path, f"{directory}/cases").glob("*.md")
            if not p.is_symlink() and p.is_file()
        }
        rows = ({"case": name, "bundled": name in bundled} for name in sorted(bundled | local))
        labels = {}
    elif args.op == "list":
        rows = (r for r in rows if args.variant is None or r["variant"] == args.variant)
        labels = {}
    else:
        labels = {"baseline": _text(args.baseline, 160), "candidate": _text(args.candidate, 160)}
        rows = _compare(rows, **labels)
    page = list(islice(rows, args.offset, args.offset + args.limit + 1))
    return {
        **labels,
        "items": page[: args.limit],
        "next_offset": args.offset + args.limit if len(page) > args.limit else None,
    }
