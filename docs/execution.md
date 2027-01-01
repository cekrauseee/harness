# Execution

The top-level primary always orchestrates. It owns the conversation in the user's language, sets technical direction, defines interfaces and acceptance criteria, steers assignments and judges the combined evidence. Agents use English with each other at every level, including questions, replies and handoffs. Literal data and localized deliverables retain their required language.

The primary [delegates feasible execution](../skills/orchestrate/SKILL.md) before detailed investigation, even for one small outcome. One worker can investigate, implement, check, correct and deliver related outcomes within authorization. When a restriction, missing capability or real limit prevents delegation, the primary explains it and performs only the necessary authorized part. For instance, if only the primary can see production timings, it can share a permitted aggregate and leave the fixture checks with the worker.

Use the current host's native tools whenever they support the required model, effort, context, permissions and lifecycle. Before choosing [managed execution](#managed-runtime), identify the missing native capability or explicit user request for that runtime. Different compatible models, a graph or Harness context records alone never require external execution. Never switch runtimes to bypass a denial.

## Scope ownership

An [assigned agent](../skills/orchestrate/SKILL.md#scope-ownership) executes its own work and reports to its direct owner. Only an authorized lead may subdivide the assignment when coordination is worthwhile. The lead remains responsible for local decisions and integration. Route questions and corrections through the lead. The primary checks shared contracts and returns local defects with evidence.

Give each behavior one writer across implementation, tests and documentation. Suggested paths help the writer start. Explicit resource and write limits still bind. If a change would affect another owner's contract or require more authority, pause that part and agree on the smallest necessary adjustment with the direct owner. Continue independent work.

Reports, failures and waiting leave ownership intact. Never duplicate active work. Reassignment requires explicit authority and a [handoff](../skills/handoff/SKILL.md) that reconciles previous changes and confirms the prior writer has stopped. User stops and execution limits take precedence.

## Native briefs

A native agent may start without the primary's history or instructions. A [brief](../skills/orchestrate/SKILL.md#brief-the-owner) can give the worker enough context to proceed in a few sentences.

> In `/work/storefront`, fix checkout so payment retries keep the discount exactly once. The `coupon-10` fixture drops from `R$100` to `R$90`, then returns to `R$100` on retry. Keep the label `Cupom aplicado`. Own the local checkout change and tests. Leave pricing rules untouched. Do not publish or delegate. Check totals before and after retry, with and without a coupon. Send me the results and remaining risks for acceptance. Use English for all agent messages.

If one retry passes but a second applies the discount again, follow up with the same worker.

> The second retry on `coupon-10` shows `R$80`. Keep the first retry fix and cover repeated retries. Verify that both retries stay at `R$90` and report the affected checks under the same limits.

When the recipient has lost context, restore the assignment, constraints and current evidence alongside the correction. The primary checks the returned totals and coverage before accepting the fix and explaining the result to the user.

## Native lifecycle

Use the host's identifiers and controls to follow up, resume, verify completion or stop each native agent you start. After compaction or interruption, reconcile active assignments, accepted results and pending effects with the host before repeating any operation. [Session links](sessions.md) preserve references across hosts. Harness run status, messages, budgets, recovery and cancellation cover only managed participants.

Within a managed run, preserve its configured graph, identity, decisions and shared limits. Native help must fit those constraints and finish or stop before its parent yields. Keep configured participants in place. A managed leaf (`helper`) executes directly. An authorized `lead` may delegate within the same run.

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

Each attempt receives its role, reporting destination, limits and [free-form brief](../skills/orchestrate/SKILL.md#brief-the-owner). Harness passes the supplied text through without translating it. Participants exchange messages and report results in English even when source material uses another language. Records, shared results and inbox messages provide context without changing the assignment's authority.

Each participant receives the corrections to its current assignment in order. Later corrections take precedence where requirements conflict. If a correction changes a label from `Revisar pedido` to `Conferir pedido` and the next asks for an empty-cart check, the worker checks `Conferir pedido` in the empty cart. Each correction appears once per decision. Two separate requests to “Add one more day” both apply.

Every selection contains `provider` (`codex`, `claude` or a [registered local adapter](adapters.md)), `model`, `effort`, and a concise `reason`. Actual model availability and effort support belong to the native provider CLI. Harness validates the selection fields and reports provider rejection. Each participant's selection appears in `run status` and stays frozen across retry and resume.

The [managed execution guide](../skills/orchestrate/references/managed-execution.md) reserves `--autonomous` for economical assistance with a clear expected benefit. The runtime enforces at most five minutes, one attempt and one concurrent participant. A full workflow requires recorded user authorization. The CLI cannot infer consent from a selection reason or a peer's message. Managed participants cannot create a new root execution or edit global settings.

The built-in managed adapters request full access. Codex uses `--sandbox danger-full-access` with `--ask-for-approval never`, and Claude uses `--dangerously-skip-permissions` with no interactive permission wait. This is an explicit launch policy, not permission inheritance from the supervising session, and applies to each new attempt, including helpers, retries, and resumed participants. Native agents remain subject to their host's permission configuration. Operating-system permissions, authentication, and enforced provider or organization policies can still prevent an operation.

The independent `read_only` assignment flag restricts Harness context mutations and instructs reconnaissance; it is not an OS sandbox for application code. Helpers cannot gain context write access their parent lacks. Harness identity, record scope, role checks, acceptance, cancellation, and execution limits remain enforced by the runtime.

When an operation needs human intervention, use the executing host's permission channel. A headless participant without one sends the exact request to its owner. Check the destination and effects before retrying. Respect a denial, retain prepared work and continue independent authorized steps.

## Delegate as the work develops

A direct task can grow into a graph without a saved workflow. The operator supplies the brief and selection. A participant authorized to coordinate may spawn a leaf or a lead when splitting the work helps. The following launches an explicitly authorized task and shows commands available to its participants. Replace the example variables with the decisions for each assignment.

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

A correction or retry preserves the selection, context and brief and requires the owner to yield. If the latest follow-up is a retry, its reason accompanies the corrections. The operator can follow up a direct task's immediate assignments while the run is waiting. Route nested follow-ups through the lead. The supervising operator accepts the task with `run decide RUN_ID --event accept --revision N --reason TEXT` after checking its result.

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

Incomplete choices are rejected before persistence. `workflow read ID` returns the definition and revision. Edit a local input copy and apply it with `workflow write ID --file FILE --revision HASH`. Validate with `workflow validate --file FILE` before execution.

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

A module coordinator uses `run decide RUN_ID --event delegate --to WORKER_ID --reason-file FILE --revision N`. The reason becomes the worker's assignment. Grant relevant records with `--context RECORD`, then yield for the results. Return gaps to that worker with `request_changes`. A new `delegate` replaces the earlier assignment and its corrections. Use `accept` or `fail` to record the decision.

Workers return useful prose in their final reply. The supervisor consumes provider events in memory, stores that reply as a message to the owner and discards the transport. `run result` returns the delivered text. A cancelled or failed attempt may have a session reference and no reply. A direct task remains awaiting operator acceptance after successful exit.

The integration coordinator can use `request_changes --to MODULE_COORDINATOR_ID` to reopen an accepted module, then yield. The module coordinator receives its original brief and all applicable corrections. The graph returns to integration after renewed acceptance. This preserves the execution deadline, attempt allowance, selections, and accumulated worker rounds. Final acceptance also requires resolution of dynamic assignments.

For a small economical reconnaissance task, without a full workflow, choose the values represented by the variables below:

```sh
harness --environment storefront run start --autonomous \
  --provider "$PROVIDER" --model "$MODEL" --effort "$EFFORT" \
  --reason "$SELECTION_REASON" --read-only --resource app \
  --text 'Locate the checkout entry points and return the relevant paths.'
```

## Limits and failure

An active managed attempt can receive one advisory during its final fifth, up to a minute before its hard deadline. The supervisor writes it to the participant inbox. The attempt gains a `warned_at` timestamp and `run wait RUN_ID --after REVISION` can return the changed state. A host may deliver a hook notification before the deadline. A stalled provider may never read it. Save evidence or report unfinished work while time remains. Cancellation and the final stop remain enforceable even when the participant cannot respond.

The supervisor needs the operating system to identify its own process and each provider using `ps`. If inspection is unavailable or its companion guard cannot start, the execution is interrupted with a reason before a provider receives the brief. Check `run status` and the host's process inspection capabilities before requesting resumption.

Defaults are 60 minutes per execution, 20 minutes per attempt, concurrency 2, 12 total attempts, and three worker rounds. The single-attempt `--autonomous` mode has the shorter bounds described above. Other assignments share the run's remaining allowance. An optional `max_retries` setting limits explicit dynamic retries, including zero to disable them. The overall `max_attempts` ceiling still covers every launch. Check `run status` for remaining time, launches and retries. The runtime checks capacity for queued work and returning owners before adding a dynamic assignment. Attempts and concurrent slots are reserved transactionally before process launch. The provider brief is released through stdin only after recording the process identity. Output is bounded to 4 MiB per attempt.

A supervisor schedules participants; a finite companion guard stops tracked process groups if the supervisor disappears or the execution deadline passes. A waiting run consumes no model tokens while awaiting an explicit decision, but its original deadline still applies. Guards do not resume models.

```sh
harness run stop RUN_ID --reason 'The user requested cancellation.'
harness run recover RUN_ID
harness run resume RUN_ID --reason 'The user requested continuation within the remaining allowance.'
```

Resuming preserves the original deadline, attempt count, selections and accumulated rounds. Check `run status`, previous results and actual effects before restarting work. Confirm who owns remaining checks and pending changes. Resolve any overlap and confirm the prior writer has stopped before another takes over. Exhausted limits require a separately authorized new execution. A message alone cannot resume a cancelled run.

Recovery inspects process identity and stops verified owned groups, including descendants whose original leader has exited. Group members must remain in the recorded POSIX session; conflicting or unverifiable ownership remains ambiguous. An ambiguous launch is not replayed automatically. `--confirm-stopped` is an operator assertion used only after verifying the uncertain process has stopped. PID alone is not used as the identity check.

These controls cover processes managed by Harness, not an independent root agent opened elsewhere. Processes sharing an OS user are not a security isolation boundary; a malicious process that escapes its group or alters local state is outside this cooperative execution model. Simultaneous loss of all supervisory processes needs operator recovery. Exact token/currency limits are not promised where provider telemetry/control is unavailable; unknown usage is null, not zero.

## Messages and hooks

`message send` persists content before notification. `message inbox` lists headers without marking them read. `message read` records reading; `message ack` idempotently records acknowledgment after reading. None means the requested work is complete.

Session-start and post-tool hooks emit brief pending-message notices for managed participants. Only a current attempt's deadline warning adds an urgent instruction. Other messages expose IDs for explicit reading. No notification grants authority. No stop hook forces continuation. A terminated participant receives pending context when explicitly resumed or when the authorized graph schedules its next turn.

For Codex and local ChatGPT, `setup --host codex` registers the hooks in `~/.codex/hooks.json` using the shared Harness launcher. Claude Code loads its bundled hook configuration. Hooks must also be reviewed and trusted in the native host. `SessionStart` provides global context for ordinary sessions; `PostToolUse` emits notices only for managed participants. Linked sessions can record local tool observations. Claude Code also supplies `PostToolUseFailure`. A hook can only deliver a warning when the host calls it.

The hooks do not provide arbitrary mid-generation interruption, and cloud-orchestrated Work does not support them. For troubleshooting, verify discovery and trust in the host's hook settings, then inspect `run status`, `run result` and the referenced session in its host when authorized. Harness retains no raw provider logs for new runs. Successful plugin installation alone does not prove hook discovery or execution.
