---
name: session
description: Link native agent history to Harness work or investigate tool delays, failures and model costs from scoped observations.
---

# Use session evidence

Start from the operator's selected environment and work. Use the [session commands](../../docs/sessions.md) to find an existing reference or link the native ID supplied by the host. Confirm the machine alias when histories come from different machines. Keep the transcript with the host. A managed attempt can acquire a reference before it finishes. Read its delivered answer with `run result` and check the attempt state separately. Never infer a session from a directory or use a reference as permission to read history.

For a cost or performance question, inspect `telemetry summary` in the narrowest useful scope. Check how many attempts were linked, calls were timed and outcomes were known. With partial coverage, state what remains uncertain. A slow tool may run in parallel or prevent expensive rework. Compare equivalent tasks and verified results before recommending a change to delegation, tools, models or effort.

When an observed problem recurs, isolate one decision or operation. Test a plausible alternative under comparable conditions, including a case where it could perform worse. Preserve the evidence and tradeoff. Use the [evaluation skill](../evaluate/SKILL.md) for a behavioral regression. Report an inconclusive result when the observations cannot discriminate between explanations.

Where the host exposes separate native sessions, use `session link --parent SESSION_ID` to preserve the direct owner of an assignment. Keep native follow-up and cancellation in that host. Record model and effort only when observed for a specific turn. A native session can change models. Use an [audit](../audit/SKILL.md) to investigate consequential cost or reliability findings.
