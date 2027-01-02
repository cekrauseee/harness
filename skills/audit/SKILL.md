---
name: audit
description: Diagnose avoidable delays, cost or unreliable results and prioritize changes during work or on request.
---

# Audit

Identify the outcome to preserve and the smallest representative scope. An audit alone leaves code, tests, settings and external systems unchanged.

## Adjust work in progress

When [observations](../session/SKILL.md#interpret-observations) suggest material waste or lost quality, try a small reversible adjustment within your authority if it can still help.

For repeated reads, distinguish pagination, truncated replies and freshness checks from duplication. Reuse retained content only when permissions still allow it and the scope, revision and requested range match.

Promptly send your direct owner the findings that change the owner's next action. If direction, commitments, authority or resource allocation must change, preserve the evidence and ask the owner to decide before repeating costly work. An authorized [interim message](../../docs/execution.md#messages-and-hooks) can wake a yielded managed owner within the run's limits. Include unresolved requests in the assignment result.

Compare the same signal before and after the adjustment at the next opportunity. Check that acceptance criteria still hold. Reverse a harmful change. Stop investigating when the likely benefit no longer justifies the cost or limits approach. Stay on task without a separate audit or full replay. [Capture](../memory/SKILL.md) a recurring lesson with its evidence and uncertainty.

## Investigate the suspected cause

Establish a baseline from the actual execution path, project measurements or [session observations](../session/SKILL.md). Check frequency, time window and coverage. Distinguish elapsed time, compute, model usage and human waiting. Account for overlap, failures, retries, review and corrections through acceptance. Token counts alone cannot establish a bill.

- **Agents** — Trace who investigated, verified and corrected each outcome. Check that the primary and leads kept to judgment, coordination and permitted delivery steps, and that workers performed the other operations. Look for repeated searches and context loads, large handoffs, idle time and costly repairs.
- **Application** — Measure a representative path and a difficult case such as cold start, large inputs or interruption before proposing caching, batching or concurrency. Use actual CPU and memory measurements where available.
- **CI and tests** — Separate queue, setup, execution and critical path. Check duplicate triggers and cache invalidation. Repeat suspect tests under controlled conditions. Inspect regressions caught and protect unique coverage.
- **Removal candidates** — Trace entry points, configuration, public interfaces, builds and downstream consumers. Check actual code and recent activity before calling an issue or PR stale. Recheck before any authorized external update.

## Rank findings

Test the strongest alternative explanation for each material finding. Consider [independent review](../orchestrate/SKILL.md) when available and likely to change the decision. Stop when more investigation would no longer affect priorities or the agreed budget runs out.

Merge overlapping findings. Rank by observed impact, risk and confidence. Give the baseline, evidence, uncertainty, proposed mechanism and smallest useful check. Separate projected gains from measurements.

For a requested improvement, implement within scope, repeat the measurement and verify preserved behavior. For recurring judgment errors, consider a sanitized [evaluation](../evaluate/SKILL.md) when the decision warrants it.
