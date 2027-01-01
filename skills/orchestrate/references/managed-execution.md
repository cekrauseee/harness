# Supervise Harness-managed execution

Preserve an existing managed assignment. For a new launch, state the missing native capability or explicit runtime request. Review [execution policy](../../../docs/execution.md) before launching. Built-in adapters request full access. Respect user authority and host restrictions. Use the executing host's approval channel when available. Headless agents can send a precise request to their owner with `message send`.

The operator is the primary. The managed task entry (`RUN.task.worker`), module and integration coordinators, and dynamic leads carry lead responsibilities. Configured workers and helpers are leaves. Follow the configured graph and route corrections through direct owners. Leads judge and integrate evidence from their workers. Leaves execute and report. See the [legacy follow-up exception](../../../docs/execution.md#managed-runtime) for pre-existing direct child assignments.

## Launch and assign

Start an authorized task with `run start`. Use `--autonomous` only when the assignment fits one economical managed attempt with a clear expected benefit. Its limits allow one managed participant, one managed launch and at most five minutes. Native worker help requires authorization and must finish or stop before the managed owner yields. A full workflow requires recorded user authorization. Give each new selection a `--provider`, `--model`, `--effort` and concise `--reason`. A [registered adapter](../../../docs/adapters.md) can supply another host. Use `--read-only` for work without writes. This restricts Harness context mutations and instructs the agent, without sandboxing application files. New runs allow native history unless the operator requests `--ephemeral`.

Check `run status` for deadlines, retries, assignments and remaining launches. Every managed turn consumes a launch. Reserve capacity for the owner's return.

When authorized to coordinate, use `run spawn` with a short title and a [focused English brief](../SKILL.md#brief-the-owner). Reserve `--lead` for explicitly authorized local coordination that needs its own judgment and integration. Add `--context` for specific records and `--after` for completed peer inputs. Reserve `--optional` for supplementary leaves whose absence cannot compromise the outcome. Issue independent assignments together, then yield with a checkpoint. An explicit, authorized interim message wakes a waiting lead before siblings finish when budgets, concurrency and deadlines permit. Ordinary results return control when the group settles.

## Resolve outstanding work

Inspect `run result`, including earlier attempts when useful. Leads use `run revise` or `run retry` for direct dynamic assignments with actionable feedback in `--reason`. Correct configured workers with `run decide` using the graph's `request_changes` transition. Yield after issuing a correction or retry. Use `run dismiss` only for a failed optional leaf after explaining why remaining evidence suffices. Required failures stay unresolved.

The operator checks integrated evidence for overall acceptance. When the run is waiting, use `run revise RUN RUN.task.worker --reason TEXT` to return corrections to the completed task entry. Use `run retry` on that entry if it failed or was interrupted and can now succeed. Route worker corrections through the lead.

For a requested reusable workflow, select models in `workflow template` output, validate the definition and save with `workflow create`. Keep configured participants in the graph. Use `run decide` with the current revision and reassess stale decisions.

The operator releases the chat turn. A supporting host can run `harness --json run wait RUN --unread` in the background. The status includes `unread_messages` for the current recipient. On resumption, use `message inbox RUN --unread`, then read and acknowledge the messages. Disclose missing chat resumption support. Preserve partial evidence at deadline warnings. The operator can cancel with `run stop RUN_ID`.

Inspect interruptions with `run status RUN_ID`. If recovery is needed after the supervisor exits, the operator can use `run recover RUN_ID`. It can stop managed processes and mark attempts interrupted. Before resuming, reconcile pending effects, uncovered work and active owners against actual state. The original budget still applies.
