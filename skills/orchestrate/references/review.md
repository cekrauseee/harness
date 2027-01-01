# Coordinate modular review

Use native tools when they support the assignment. A graph alone never requires managed execution. In an existing managed graph, preserve configured roles, model choices, granted context, rounds, deadlines and shared attempt limits. Only managed graphs use the transitions below.

## Assign review coverage

Partition the change by meaningful responsibilities. Review boundaries may differ from implementation boundaries. Split only when it helps reviewers understand the change.

The module coordinator owns local decisions, follow-up and module acceptance. Identify the relevant contracts, code boundaries and evidence needed for judgment. State in the [brief](../SKILL.md#brief-the-owner) whether the reviewer may make corrections. Preserve one writer for the behavior under review. Escalate only gaps in authority, capability or information while retaining responsibility.

The worker follows the [review skill](../../review/SKILL.md). Investigate the assigned behavior deeply, support findings with evidence and verify any authorized patches. Return findings, corrections, checks and unresolved concerns.

## Resolve findings

The coordinator checks the patch and its evidence against the module criteria. Preserve valid work between corrections. In a managed graph, give the worker its brief in the `delegate` reason and use `request_changes` for corrections within that assignment. Yield for the worker's result. Avoid busy polling.

The integration coordinator owns final acceptance. Check shared interfaces and combined behavior across locally accepted modules. Return integration defects through the responsible module coordinator. Never bypass it to direct its workers or fix the module yourself.

In a managed graph, use `request_changes --to MODULE_COORDINATOR_ID` to reopen an accepted module, then yield. Preserve accumulated rounds and scope. Accept only after resolving all module and helper work. Honor stops and return unresolved findings with evidence before limits expire.
