# Coordinate modular development

Use native tools when they support the assignment. A graph alone never requires managed execution. In an existing managed graph, preserve configured roles, model choices, granted context, rounds, deadlines and shared attempt limits. Only managed graphs use the transitions below.

## Assign a module

The primary defines the plan, module boundaries, dependencies, interfaces and observable acceptance criteria. Choose provider, model and effort for each assignment using the [orchestration skill](../SKILL.md).

The module coordinator owns local decisions, corrections and module acceptance. Inspect relevant code and prepare a technical plan covering changes and checks. Give the worker a bounded brief and only the necessary context. Escalate specific gaps in authority, capability or information while retaining responsibility.

In a managed graph, assign the configured worker with `run decide RUN_ID --event delegate --to WORKER_ID --reason BRIEF --revision N`. Supply the [worker's brief](../SKILL.md#brief-the-owner) and the current revision. Grant required records explicitly with `--context RECORD`. Keep plans in the coordinator's assigned work artifacts. Yield so the worker can run.

## Verify and integrate

The worker follows project conventions, implements the assigned behavior and runs proportionate checks. Return evidence and remaining issues to the coordinator for judgment.

The coordinator checks the module contract. Preserve valid work and return gaps to the same worker with supporting evidence and the expected check. Use `request_changes` in a managed graph and yield. Accept only when the contract holds and explain why.

The integration coordinator owns final acceptance. Check shared contracts and combined behavior after local acceptance. Return integration defects through the responsible coordinator. Never bypass it to direct its workers or fix the module yourself.

In a managed graph, use `request_changes --to MODULE_COORDINATOR_ID` to reopen an accepted module, then yield. Existing limits and accumulated rounds still apply. Require all modules and assigned helpers to meet their contracts before acceptance. Honor stops and return unresolved work with evidence before limits expire.
