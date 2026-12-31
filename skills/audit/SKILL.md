---
name: audit
description: Investigate cost, waiting time, redundant work, CI or test quality using measured evidence and independent challenge.
---

# Audit an expensive or unreliable process

Agree on the outcome that must stay correct and the boundary being investigated. Start with the narrowest representative work, fixture, project or workflow. For an audit, report findings and leave code, tests, account settings and external systems unchanged. Carry a requested improvement through implementation and verification within its authorized scope.

## Find a real bottleneck

Use [session evidence](../session/SKILL.md), relevant project measurements and the actual execution path. Check what was measured, the time window and how often it happens. Separate elapsed time, compute consumed, model usage and human waiting. Concurrent operations overlap. Track failures, retries, review and correction effort through the accepted result. Never infer a bill from token counts alone.

- For agents, look for repeated searches, large handoffs, idle waits, repeated context loading and assignments whose answers need substantial repair. Ask whether a recurring operation has a stable mechanical core that a tool could perform.
- For the application, measure a representative path before proposing caching, batching or parallelism. Check a difficult case such as a large account, a cold start or an interrupted request. Record CPU and memory only when a relevant measurement exists.
- For CI, distinguish queue, setup, execution and the critical path. Check for duplicate triggers and cache invalidation. Repeat suspicious tests under controlled conditions and examine actual regressions caught. Protect unique coverage even when a test is slow.
- For proposed cleanup, establish the use of each candidate through entry points, configuration, public interfaces, build steps and downstream consumers. For stale issues or PRs, check the actual code and recent activity before proposing action. Recheck before any authorized external update.

## Challenge and verify

Name the strongest explanation that would invalidate each material finding. Seek counterexamples. A focused independent reviewer can help when the decision is uncertain and [delegation](../orchestrate/SKILL.md) is available. Merge overlapping findings. Stop when additional investigation ceases to change the decision or the agreed budget runs out.

Rank findings by observed impact, risk and confidence. State the baseline, proposed mechanism, relevant evidence, uncertainty and smallest useful check. Separate projections from measured changes. For an authorized improvement, repeat the same measurement and verify the preserved behavior. For recurrent judgment errors, create a sanitized [evaluation](../evaluate/SKILL.md) and confirm that the original behavior can be reproduced.
