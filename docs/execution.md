# Execution

The top-level primary collaborates with the user, owns technical decisions and defines acceptance criteria and interfaces. It turns the request into focused assignments, steers owners as requirements change and judges the combined evidence before explaining the outcome.

The primary [delegates separable execution](../skills/orchestrate/SKILL.md) for each requested outcome, even on small tasks. One worker can investigate, implement, check, correct and deliver several related outcomes within authorization. Split independent work when the benefit justifies coordination. Add a lead when a coherent part needs its own decisions and integration. If restrictions, capabilities or limits prevent delegation, explain the constraint and perform only the necessary authorized steps directly.

Work can be continuous across sessions and execution mechanisms. Use the current host's native agent tools whenever they support the assignment's required model, effort, context, permissions, and lifecycle. Harness-managed execution is an exception for a concrete required capability unavailable natively or an explicit user request for that runtime. State the capability gap or explicit runtime request before choosing managed execution. Different compatible models, a graph, or Harness context records do not themselves require external execution. Choose from the session's actual tools and supported controls; denied permission must not be bypassed through another runtime.

Native agents use the host's identifiers and lifecycle. [Link their sessions](sessions.md) to preserve evidence and ownership across hosts. Harness records can retain their context, decisions, and results, but native agents are not registered managed participants. Harness run status, messages, budgets, recovery, and cancellation cover only the participants and processes it manages. Each delegating agent must account for completion and stopping of the native agents it starts, while respecting assigned scope ownership. Do not present native activity as supervised by Harness.

Within an existing managed run, preserve its configured graph, identity, decisions, and shared limits. A native helper remains part of its parent's assignment and must finish or be stopped before the parent returns. Native delegation is appropriate only when those constraints can be honored; it does not replace configured graph participants. A managed leaf (`helper`) returns a focused result. A managed `lead` may delegate within the same run.

## Scope ownership

An [assigned owner](../skills/orchestrate/SKILL.md#scope-ownership) conducts execution and decides within the agreed scope, permissions, limits, and acceptance responsibilities. The primary's delegation default ends at the assignment boundary. A leaf executes directly and a lead may split work within its mandate. Ancestors route requests and corrections through the owner instead of taking over the work or directing its participants. Integration review evaluates shared contracts and returns local defects to the relevant owner.

Escalation carries the specific issue that exceeds the assignment's scope, authority, or capabilities. The owner retains responsibility for the rest. Progress reports, help requests, failures, and waiting do not transfer ownership. Reassignment requires explicit authorization and a handoff that reconciles active work. The user's stop and execution limits take precedence.

For example, a user asks why a checkout slowed down and whether a patch preserves discounts. A worker locates the slow query. That finding leaves both the timing of the fix and the discount behavior to verify. Extend the assignment to measure the patched checkout and check discounted totals, or assign an independent check where useful. If only the primary can see production timings, it can supply an authorized aggregate and leave the fixture checks with the worker. The primary compares the evidence and answers both questions, including any uncertainty about the live result.

## Adjust work as evidence arrives

Watch for repeated effort, delays and quality risks that affect the current priority. Test a competing explanation before changing course. Try the smallest authorized adjustment and compare quality and cost before continuing. When a consequential tradeoff remains open, [deliberate](../skills/deliberate/SKILL.md) with authorized peers if independent views could change the decision. The owner decides or escalates the unresolved question when further discussion stops helping or the agreed limit is reached.

When a trace takes several reads, check which pages and revisions each read returned. Reuse a verified result within its original scope while it remains available, current and authorized. A changed revision or an incomplete page can require another read. Compare findings against the source and measure elapsed time and reads. Send actionable evidence to an active owner while it can still change the remaining work.

An ordinary message cannot wake a managed owner that has yielded. When repetition could be costly, assign a small initial batch and return findings at the handoff. The owner can adjust the remainder once the group settles. Native scheduling stays with the host.

Only the operator can run [telemetry](sessions.md) and [evaluation](evaluations.md) commands. Final managed usage, when reported, arrives after the attempt. During work, use observable delays, retries and direct checks. Leave unmeasured costs unknown.

## Model selection

The delegating agent chooses provider, model and reasoning effort within explicit user choices, budget and host controls. Use the best available frontier model with high reasoning effort to set direction, weigh priorities, resolve ambiguity, deliberate or judge consequential integration and acceptance. This applies to a worker making those decisions too. Reserve lighter settings for bounded, verifiable operations.

Check native overrides and inheritance. If the required capability is unavailable, raise the gap with the owner or user before settling the decision. Continue independent bounded work. [Selection guidance](../skills/orchestrate/references/models.md) informs agent judgment. Harness supplies no model ranking, role defaults or automatic substitutions.

## Managed runtime

The remaining contracts describe Harness-managed execution. Each execution has finite limits and may contain multiple attempts and resumptions. Harness invokes authenticated provider CLIs, keeps operational state in SQLite, and starts local supervisory processes only for that execution.

Every selection contains `provider` (`codex`, `claude` or a [registered local adapter](adapters.md)), `model`, `effort`, and a concise `reason`. Actual model availability and effort support belong to the native provider CLI. Harness validates the selection fields and reports provider rejection. Each participant's selection appears in `run status` and stays frozen across retry and resume.

The [managed execution guide](../skills/orchestrate/references/managed-execution.md) reserves `--autonomous` for economical assistance with a clear expected benefit. The runtime enforces at most five minutes, one attempt and one concurrent participant. A full workflow requires recorded user authorization. The CLI cannot infer consent from a selection reason or a peer's message. Managed participants cannot create a new root execution or edit global settings.

The built-in managed adapters request full access. Codex uses `--sandbox danger-full-access` with `--ask-for-approval never`, and Claude uses `--dangerously-skip-permissions` with no interactive permission wait. This is an explicit launch policy, not permission inheritance from the supervising session, and applies to each new attempt, including helpers, retries, and resumed participants. Native agents remain subject to their host's permission configuration. Operating-system permissions, authentication, and enforced provider or organization policies can still prevent an operation.

The independent `read_only` assignment flag restricts Harness context mutations and instructs reconnaissance; it is not an OS sandbox for application code. Helpers cannot gain context write access their parent lacks. Harness identity, record scope, role checks, acceptance, cancellation, and execution limits remain enforced by the runtime.

When an operation needs human intervention, use the executing host's permission channel. A headless participant without one sends the exact request to its owner. Check the destination and effects before retrying. Respect a denial, retain prepared work and continue independent authorized steps.

## Delegate as the work develops

A direct task can grow into a graph without a saved workflow. The operator supplies the brief and selection. The assigned agent can spawn a single leaf or a lead. For instance, the following launches an explicitly authorized task and then shows commands available to its participants. Replace the example variables with the decisions for each assignment.

```sh
# Operator
harness --environment storefront --work checkout run start --resource app \
  --provider "$PROVIDER" --model "$MODEL" --effort "$EFFORT" --reason "$WHY" \
  --authorization "$AUTHORIZATION" --file /path/to/brief.md

# Managed owner
harness run spawn "$RUN" --lead --read-only --title 'Query latency' \
  --provider "$PROVIDER" --model "$MODEL" --effort "$EFFORT" --reason "$WHY" \
  --text 'Own the trace investigation and verify which queries affect latency.'

# Lead, after an earlier direct assignment has completed
harness run spawn "$RUN" --after "$TRACE_READER" --title 'Check the proposed cause' \
  --provider "$PROVIDER" --model "$MODEL" --effort "$EFFORT" --reason "$WHY" \
  --text 'Check the shared findings against the slow fixture and return contrary evidence.'
```

Issue independent assignments in the same turn and yield with a short checkpoint. Every managed launch consumes one attempt, including the owner's return. Children start after the owner yields. The last active child returns control to its direct owner, including when something failed. A returning owner receives its brief, the previous attempt reference and instructions for inspecting the results. The new turn may have a different native session. Use `run result RUN_ID PARTICIPANT_ID --attempt ATTEMPT_ID` to inspect an earlier turn.

Children inherit their owner's resource, run limits, baseline record access and any read-only restriction. Grant additional accessible records with repeated `--context RECORD` flags. Dynamic participants see their own attempts, direct children and the completed peer inputs explicitly shared with them. Each `--after` binds the current completed attempt of a direct child of the delegating owner. Later revisions do not change the input. Create dependent work only after its inputs exist. File writes in the shared resource still need coordination.

- Use `run revise RUN_ID PARTICIPANT_ID --reason TEXT` to return a correction to the owner of a completed assignment.
- Use `run retry RUN_ID PARTICIPANT_ID --reason TEXT` when a failed or interrupted assignment can now succeed. Inspect ambiguous process state first.
- Use `run dismiss RUN_ID PARTICIPANT_ID --reason TEXT` only as the direct owner of a failed or interrupted leaf marked `--optional` at creation. A required failure remains unresolved.

A correction or retry preserves the selection and context, carries the new reason to the child and requires the owner to yield. The operator can follow up a direct task's immediate assignments while the run is waiting. Route nested follow-ups through the lead. The supervising operator accepts the task with `run decide RUN_ID --event accept --revision N --reason TEXT` after checking its result.

New runs permit [native session persistence](sessions.md) unless started with `--ephemeral`. This choice applies across the run. Harness records the brief, decisions, messages, attempt state and measured usage. The host controls conversation retention and native resumption.

## Define a workflow

Request a module graph template through the tool:

```sh
harness --environment storefront --work checkout workflow template \
  --mode develop --module payments --resource app \
  --context environments/storefront/work/checkout/payments.md
```

The returned `definition` leaves each node's and integration coordinator's `selection` as `null`. Complete those choices in a local input file, then save the definition:

```sh
harness --environment storefront --work checkout workflow create checkout-dev \
  --file /path/to/checkout-dev.json
```

Incomplete choices are rejected before persistence. `workflow read` returns the definition and revision. Edit a local input copy and apply it with `workflow write --file FILE --revision HASH`. Validate with `workflow validate --file FILE` before execution.

The JSON definition contains:

- `version: 1` and `mode: develop|review`.
- `limits`: `seconds`, `attempt_seconds`, `concurrency`, `max_attempts`, `max_rounds`.
- `modules`: unique IDs, registered local resources, optional module dependencies, entry coordinator, explicit coordinator/worker nodes with model selections and context references, and graph edges.
- `integration`: the selection, resource, and context of the final integration coordinator.

Nodes and integration may set `read_only: true` independently of model choice. A workflow launch uses the saved per-assignment selections; launch-wide model overrides are rejected. A saved definition may be reused when its choices still suit the task and current availability.

Each module has one coordinator and 1–16 configured workers. Edges enumerate `delegate`, `request_changes`, `result`, and `accept`. Correction loops are bounded. Module dependencies are acyclic; the worker/coordinator graph intentionally has loops. Use these reusable templates for explicitly configured responsibilities. Dynamic leads can also participate within a configured module.

```text
Macro modules
├── Module coordinator → delegate → Worker(s)
│   └── inspect ← result ────────────┘
│       ├── request_changes → Worker(s)
│       └── accept module
└── Integration coordinator
    ├── request_changes → Module coordinator
    └── accept execution
```

Tests are steps inside development and review. A review can use different module boundaries. The coordinator makes the cognitive judgment; the runtime validates the role, expected state revision, allowed transition, and remaining limits. Process success alone never produces acceptance.

## Start and decide

```sh
harness --environment storefront --work checkout run start \
  --workflow checkout-dev --file /path/to/brief.md \
  --authorization 'The user requested this development workflow.'

harness run status RUN_ID
harness run wait RUN_ID --seconds 30 --after REVISION
harness run result RUN_ID PARTICIPANT_ID
```

A coordinator uses `run decide RUN_ID --event delegate --to WORKER_ID --reason-file FILE --revision N`. Add explicit `--context RECORD` references to grant generated micro plans within the coordinator's accessible context. It yields its turn after delegation; the graph returns control after worker results. Use `request_changes`, `accept`, or `fail` as appropriate.

Workers return useful prose in their final reply. The supervisor consumes provider events in memory, stores that reply as a message to the owner and discards the transport. `run result` returns the delivered text. A cancelled or failed attempt may have a session reference and no reply. A direct task remains awaiting operator acceptance after successful exit.

The integration coordinator can use `request_changes --to MODULE_COORDINATOR_ID` to reopen an accepted module, then yield. The module receives the correction with its original brief; the graph returns to integration after renewed acceptance. This preserves the execution deadline, attempt allowance, selections, and accumulated worker rounds. Final acceptance also requires resolution of dynamic assignments.

For a small economical reconnaissance task, without a full workflow, choose the values represented by the variables below:

```sh
harness --environment storefront run start --autonomous \
  --provider "$PROVIDER" --model "$MODEL" --effort "$EFFORT" \
  --reason "$SELECTION_REASON" --read-only --resource app \
  --text 'Locate the checkout entry points and return the relevant paths.'
```

## Limits and failure

An active managed attempt can receive one advisory during its final fifth, up to a minute before its hard deadline. The supervisor writes it to the participant inbox. The attempt gains a `warned_at` timestamp and `run wait --after REVISION` can return the changed state. A host may deliver a hook notification before the deadline. A stalled provider may never read it. Save evidence or report unfinished work while time remains. Cancellation and the final stop remain enforceable even when the participant cannot respond.

The supervisor needs the operating system to identify its own process and each provider using `ps`. If inspection is unavailable or its companion guard cannot start, the execution is interrupted with a reason before a provider receives the brief. Check `run status` and the host's process inspection capabilities before requesting resumption.

Defaults are 60 minutes per execution, 20 minutes per attempt, concurrency 2, 12 total attempts, and three worker rounds. The single-attempt `--autonomous` mode has the shorter bounds described above. Other assignments share the run's remaining allowance. An optional `max_retries` setting limits explicit dynamic retries, including zero to disable them. The overall `max_attempts` ceiling still covers every launch. Check `run status` for remaining time, launches and retries. The runtime checks capacity for queued work and returning owners before adding a dynamic assignment. Attempts and concurrent slots are reserved transactionally before process launch. The provider brief is released through stdin only after recording the process identity. Output is bounded to 4 MiB per attempt.

A supervisor schedules participants; a finite companion guard stops tracked process groups if the supervisor disappears or the execution deadline passes. A waiting run consumes no model tokens while awaiting an explicit decision, but its original deadline still applies. Guards do not resume models.

```sh
harness run stop RUN_ID --reason 'The user requested cancellation.'
harness run recover RUN_ID
harness run resume RUN_ID --reason 'The user requested continuation within the remaining allowance.'
```

Resuming preserves the original deadline, attempt count, selections, and accumulated rounds. Exhausted limits require a separately authorized new execution, not an implicit reset. A human cancellation does not resume because a message arrives.

Recovery inspects process identity and stops verified owned groups, including descendants whose original leader has exited. Group members must remain in the recorded POSIX session; conflicting or unverifiable ownership remains ambiguous. An ambiguous launch is not replayed automatically. `--confirm-stopped` is an operator assertion used only after verifying the uncertain process has stopped. PID alone is not used as the identity check.

These controls cover processes managed by Harness, not an independent root agent opened elsewhere. Processes sharing an OS user are not a security isolation boundary; a malicious process that escapes its group or alters local state is outside this cooperative execution model. Simultaneous loss of all supervisory processes needs operator recovery. Exact token/currency limits are not promised where provider telemetry/control is unavailable; unknown usage is null, not zero.

## Messages and hooks

`message send` persists content before notification. `message inbox` lists headers without marking them read. `message read` records reading; `message ack` idempotently records acknowledgment after reading. None means the requested work is complete.

Session-start and post-tool hooks emit brief pending-message notices for managed participants. Only a current attempt's deadline warning adds an urgent instruction. Other messages expose IDs for explicit reading. No notification grants authority. No stop hook forces continuation. A terminated participant receives pending context when explicitly resumed or when the authorized graph schedules its next turn.

For Codex and local ChatGPT, `setup --host codex` registers the hooks in `~/.codex/hooks.json` using the shared Harness launcher. Claude Code loads its bundled hook configuration. Hooks must also be reviewed and trusted in the native host. `SessionStart` provides global context for ordinary sessions; `PostToolUse` emits notices only for managed participants. Linked sessions can record local tool observations. Claude Code also supplies `PostToolUseFailure`. A hook can only deliver a warning when the host calls it.

The hooks do not provide arbitrary mid-generation interruption, and cloud-orchestrated Work does not support them. For troubleshooting, verify discovery and trust in the host's hook settings, then inspect `run status`, `run result` and the referenced session in its host when authorized. Harness retains no raw provider logs for new runs. Successful plugin installation alone does not prove hook discovery or execution.
