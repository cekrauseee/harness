---
name: session
description: Link native history or inspect observed activity, waiting time and usage in active or past work.
---

# Session evidence

Use the operator's selected environment and optional work. Keep transcripts, resumption, native follow-up and cancellation with the host. A reference grants no access and imports no history.

## Locate an execution

Find a reference with `session list` or use [session link](../../docs/sessions.md#link-an-existing-session) with the host's native ID. Confirm the machine alias across machines. Never infer identity from a directory. For distinct child sessions, use `session link --parent SESSION_ID` with the direct owner's Harness reference.

Managed attempts can acquire a reference before completion. Check the attempt state in `run status` separately from the answer in `run result`.

## Interpret observations

Use observations already available for the relevant operation. `telemetry summary` requires operator access. Request missing evidence through the direct owner and use the narrowest useful scope to check linked attempts, timed calls and known outcomes. Report coverage for metrics that affect the answer. Attribute model and effort only to turns where observed. Missing values stay unknown.

Keep [attempts, turns and tools](../../docs/sessions.md#measure-a-turn-or-tool-call) separate. To identify actual waiting, check what blocked the next useful action. A 30-second call overlapping 25 seconds of useful work may add only five seconds of delay. Duration alone cannot establish the bottleneck.

Use [diagnosis](../audit/SKILL.md#adjust-work-in-progress) when an observation could change the current approach. No extra logging is required.
