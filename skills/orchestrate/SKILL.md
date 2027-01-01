---
name: orchestrate
description: Assign execution by role, choose models and effort, and steer direct owners through correction and acceptance.
---

# Orchestrate

## Assign an outcome

The primary owns the user conversation, direction and overall acceptance. Assign all execution, including small lookups, through an explicitly authorized lead. Reuse one suitable lead for related work and avoid extra layers. Conversation alone needs no assignment.

Leads own local judgments and assign the investigation, implementation, verification and any authorized delivery to leaf workers. Workers execute the assignment and return evidence to the lead without delegating. Raise gaps through the direct owner. Keep authorized independent work moving.

Split work when dependencies, parallel progress or independent judgment justify it. Keep other lead layers only where authorized and needed by the graph. Give each behavior and shared surface one writer, even across files. Pass verified inputs to dependent owners. Give an independent reviewer a distinct question and clear write limits.

## Brief the owner

Write the shortest [brief](../../docs/execution.md#native-briefs) the recipient can act on independently. State the outcome and why it matters. Supply relevant facts, accessible inputs and user constraints. Flag assumptions. Define what the agent can decide or change, shared interfaces, dependencies, limits and who accepts the result. Specify what to verify and which evidence and open issues to return. Leave routine methods to the owner.

Use English for every exchange between agents, including replies and nested assignments. Preserve literal values and required output languages. Native agents may inherit neither instructions nor history. Include the language rule, role and delegation authority in their brief. Omit unrelated history and never just forward the user's prompt.

## Choose a model and execution mechanism

Honor deliberate user choices, budgets and host constraints. Choose and explicitly set the model and reasoning effort independently for every assignment. Verify the effective settings wherever the host exposes them. Never carry a higher parent setting forward by default.

- Start simple searches, thread or code reading, extraction and straightforward interpretation with the lightest reliable model and minimal effort where supported.
- Default bounded implementation, tests and mechanical edits to a capable intermediate model at moderate effort.
- Use the best available frontier model with high reasoning effort for consequential judgments, including setting direction, resolving ambiguity, deliberation, integration and acceptance.

Raise capability or effort only for a specific challenge or evidence that cheaper settings fall short. Reserve the highest effort for an explicit need.

Use native tools when they support the required model, effort, context, permissions and lifecycle. Check that per-assignment overrides take effect. Raise unavailable selections through the direct owner before proceeding with the affected assignment. Keep native identifiers for follow-up and cancellation. Account for every agent you start and reserve budget for corrections, review and owner returns.

- For recurring choices, check category evidence and comparable [session observations](../session/SKILL.md). Use [model guidance](references/models.md) for recurring, consequential or uncertain selections.
- Use [managed execution](references/managed-execution.md) for an existing managed assignment, a concrete missing capability or an explicit request for that runtime. State the gap or request before launch. Preserve configured participants, transitions and shared limits.
- Use [modular development](references/develop.md) or [modular review](references/review.md) only when coordinating those workflows.

## Dispatch and resume

Dispatch asynchronously. The primary releases the turn to a host that resumes it on user or direct-lead events while work continues. Avoid blocking joins and primary polling. Disclose a host that lacks this lifecycle and raise the gap through the owner before dispatch.

Send actionable evidence to your direct owner as it becomes available. In managed execution, authorized interim messages can wake a yielded owner before siblings finish, subject to budgets, concurrency and deadlines. The operator's chat resumes only if its host supports that lifecycle.

## Scope ownership

Owners follow the assigned behavior across relevant files. Treat suggested paths as starting points and respect explicit restrictions. If work would cross a boundary or conflict with another writer, pause that part. Give the direct owner the reason and smallest proposed change. Get agreement from the responsible owner and any required permission before proceeding. Continue independent work.

Route feedback through the direct owner. Reports, failures, waiting and requests for help leave ownership intact. Reassignment requires explicit authorization and a [handoff](../handoff/SKILL.md) that accounts for existing work and confirms the previous writer has stopped.

Use the executing host's permission channel. State the operation, destination, consequence and reason. Without that channel, send the precise request to your owner and continue independent work. Respect denials. Never switch runtimes to bypass restrictions. Honor user stops immediately.

## Steer and accept

Address user and direct-owner events promptly. Check who owns the remaining work when evidence or scope changes. Extend the existing assignment within your authority or assign uncovered work. Route changes through affected owners and preserve independent work, valid results and approvals.

For repeated corrections or delays, challenge the suspected cause. Test the smallest authorized adjustment and compare quality and cost before expanding it. Use [audit](../audit/SKILL.md) for deeper diagnosis and [deliberate](../deliberate/SKILL.md) when independent judgment could settle a consequential tradeoff.

When repetition risks waste, assign a small first batch and return findings before continuing. Use direct observations during the attempt. Final usage comes later. Ask the operator for telemetry or evaluations when needed.

After compaction, interruption or resumption, recover the latest decisions, active owners, evidence, pending effects and limits. Check actual state and reconnect to existing agents before launching more work. Retry only when a change or new evidence justifies it. Save a checkpoint and return unresolved work before limits expire.

Leads check and integrate worker evidence against local criteria. Return missing checks and corrections to the same worker with the observed gap and expected result. The primary checks the integrated evidence and decides overall acceptance. Route integration gaps through the responsible lead.
