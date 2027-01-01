# Supervise Harness-managed execution

Preserve an existing managed assignment. For a new launch, state the missing native capability or explicit runtime request. Review [execution policy](../../../docs/execution.md) before launching. Built-in adapters request full access. Respect user authority and host restrictions. Use the executing host's approval channel when available. Headless agents can send a precise request to their owner with `message send`.

## Launch and assign

Start an authorized task with `run start`. Use `--autonomous` only for a single economical attempt with a clear expected benefit. A full workflow requires recorded user authorization. Give each new selection a `--provider`, `--model`, `--effort` and concise `--reason`. A [registered adapter](../../../docs/adapters.md) can supply another host. Use `--read-only` for work without writes. This restricts Harness context mutations and instructs the agent, without sandboxing application files. New runs allow native history unless the operator requests `--ephemeral`.

Check `run status` for deadlines, retries, assignments and remaining launches. Every managed turn consumes a launch. Reserve capacity for the owner's return.

When authorized to coordinate, use `run spawn` with a short title and a [focused English brief](../SKILL.md#brief-the-owner). Add `--lead` for local coordination, `--context` for specific records and `--after` for completed peer inputs. Reserve `--optional` for supplementary leaves whose absence cannot compromise the outcome. Issue independent assignments together, then yield with a checkpoint. The owner returns when the group settles.

## Resolve outstanding work

Inspect `run result`, including earlier attempts when useful. Give actionable feedback to the same owner with `--reason`. Use `run revise` for corrections or `run retry` for a failed or interrupted attempt that can now succeed. Yield after either. Use `run dismiss` only for a failed optional leaf after explaining why remaining evidence suffices. Required failures stay unresolved. Only the operator accepts the direct task.

For a requested reusable workflow, select models in `workflow template` output, validate the definition and save with `workflow create`. Keep configured participants in the graph. Use `run decide` with the current revision and reassess stale decisions.

Use `run wait` for state changes and `message inbox`, `message read` and `message ack` for requests. Preserve partial evidence at deadline warnings. The operator can cancel with `run stop RUN_ID`.

Inspect interruptions with `run status RUN_ID`. If recovery is needed after the supervisor exits, the operator can use `run recover RUN_ID`. It can stop managed processes and mark attempts interrupted. Before resuming, reconcile pending effects, uncovered work and active owners against actual state. The original budget still applies.
