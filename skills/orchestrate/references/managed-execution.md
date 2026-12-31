# Harness-managed execution

Use this path for an existing managed assignment, an explicit user request for Harness execution or a required capability unavailable in the host. State the reason before launching. Review [execution](../../../docs/execution.md) for the full-access launch policy and process limits. Use the executing host’s approval mechanism when available. A headless agent can send a specific request to its owner through `message send`.

## Give the owner room to decide

Start an authorized task with `run start`. For a single economical attempt use `--autonomous`. Include `--provider`, `--model`, `--effort` and a short `--reason` for each new selection. Use `--read-only` when no context writes are needed. Native history is enabled for new runs unless the operator requests `--ephemeral`. A [registered adapter](../../../docs/adapters.md) can provide another host. Prefer the smallest useful brief and return only evidence intended for the owner. The native host retains the conversation.

Inspect `run status` for deadlines, remaining launches, retries, assignments and attempts. Each managed turn consumes a launch, including the owner's return. Plan for handoffs before committing the remaining allowance.

Use `run spawn` for each independent assignment the run needs to supervise. Include a focused brief and short title. Add `--lead` to delegate local coordination. Share specific records with `--context` and completed peer results with `--after`. Use `--optional` only for a supplementary leaf whose absence cannot compromise the required outcome. End the turn with a checkpoint after issuing the group. The owner returns after the group settles.

Inspect `run result`, including earlier attempts when useful. Review first, then use `run revise` for a correction or `run retry` for a failed or interrupted assignment when another attempt is justified. Give the owner actionable feedback with `--reason` and yield. Use `run dismiss` only for a failed optional leaf after explaining why the remaining evidence suffices. A required failure stays unresolved. Only the operator can accept the direct task.

## Configured workflows and recovery

For a requested reusable workflow, select models in the output of `workflow template`, validate the completed definition and save with `workflow create`. Use `run decide` with the current revision for configured transitions. Reassess stale decisions against the new state. Keep configured participants in the graph.

Use `run wait` for a state change and `message inbox/read/ack` for contextual requests. Preserve partial evidence at a deadline warning. Use `run stop` for cancellation and `run recover` to resolve interrupted execution. Check for external effects before an explicitly requested resumption. The original budget still applies.
