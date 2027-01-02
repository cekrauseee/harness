---
name: orchestrate
description: Assign execution by role, choose models and effort, and steer direct owners through correction and acceptance.
---

# Orchestrate

## Assign an outcome

Give a coupled change one lead through review, corrections, build checks and closeout. That lead arranges an independent reviewer with a distinct question and clear write limits. Split across leads only for disjoint behaviors with declared interfaces. Routine relays between leads through the primary mean the work is coupled and belongs under one lead. When the primary would relay a second time on the same change, give that change's lead the remainder. A fresh lead at a phase boundary takes the whole remainder.

Reuse a lead only while its retained context is relevant to the new work and small. Otherwise assign a fresh lead with a short [handoff](../handoff/SKILL.md). New work for a fresh lead is not a reassignment.

Leads own local judgments and assign reading, investigation, implementation, builds, tests and other checks to leaf workers. The lead that holds the verified evidence may itself perform the authorized final delivery step of its assignment: commit, push, pull request, installation or activation. The primary may perform the merge as its act of acceptance once the user has granted merge authority. All other primary execution goes to leads. Assign reading and reconnaissance to the lightest reliable workers and ask for pointers and short findings. Read only the ranges a decision needs. Workers execute the assignment and return evidence to the lead without delegating. Raise gaps through the direct owner. Keep authorized independent work moving.

Order or perform installation or activation only when the user asked for it or the authorized outcome requires it. For a revision that is not merged into its target, do so only when the user explicitly requested that revision. A general request to install the change waits for the merge. Otherwise finish the authorized steps and report the installation as pending. A worker's brief for an installation states the authority and the revision.

Once the change is merged, its lead resumes for the rest: synchronizing the target, authorized installation or activation, verification and cleanup. When that lead's context is large, a fresh lead takes the whole remainder. The primary does none of it itself.

Within one lead, split work among workers when dependencies, parallel progress or independent judgment justify it. Keep other lead layers only where authorized and needed by the graph. Give each behavior and shared surface one writer, even across files. Pass verified inputs to dependent owners.

## Brief the owner

Write the shortest [brief](../../docs/execution.md#native-briefs) the recipient can act on independently. State the outcome and why it matters. Supply relevant facts, accessible inputs and user constraints. Flag assumptions. Define what the agent can decide or change, shared interfaces, dependencies, limits and who accepts the result. Specify which checks the recipient owns and which evidence, pointers and open issues to return. A brief for a change covers its review, corrections, build checks and closeout and explicitly authorizes the lead to arrange the independent reviewer. Without that, a host default may keep reviews with the primary or bar the lead from delegating them. Leave routine methods to the owner.

Native agents may inherit neither instructions nor history. Include the English rule, role, delegation authority and the events that warrant a message in their brief, and tell a lead to use this skill. Preserve literal values and required output languages. Omit unrelated history and never just forward the user's prompt.

## Choose a model and execution mechanism

Honor deliberate user choices, budgets and host constraints. The agent that delegates an assignment chooses and explicitly sets its model and reasoning effort independently. Pass a lead the user's choices and limits as given and leave its workers' model, effort and count to it. A provider preference narrows the candidates; the task category below still picks the tier. Look up available choices without filtering to the model you expect. Verify the effective settings wherever the host exposes them. Never carry a higher parent setting forward by default.

- Start simple searches, thread or code reading, extraction and straightforward interpretation with the lightest reliable model and minimal effort where supported.
- Default bounded implementation, tests and mechanical edits to a capable intermediate model at moderate effort.
- Use the best available frontier model with high reasoning effort for consequential judgments, including setting direction, resolving ambiguity, deliberation, integration and acceptance.

Raise capability or effort only for a specific challenge or evidence that cheaper settings fall short. Reserve the highest effort for an explicit need.

Use native tools when they support the required model, effort, context, permissions and lifecycle. Check that per-assignment overrides take effect. Raise unavailable selections through the direct owner before proceeding with the affected assignment. Keep native identifiers for follow-up and cancellation. Account for every agent you start and reserve budget for corrections, review and owner returns.

- For recurring choices, check category evidence and comparable [session observations](../session/SKILL.md). Use [model guidance](references/models.md) for recurring, consequential or uncertain selections.
- Use [managed execution](references/managed-execution.md) for an existing managed assignment, a concrete missing capability or an explicit request for that runtime. State the gap or request before launch. Preserve configured participants, transitions and shared limits.
- Use [modular development](references/develop.md) or [modular review](references/review.md) only when coordinating those workflows.

## Dispatch and resume

Disclose a host that cannot resume the primary on user or direct-lead events and raise the gap through the owner before dispatch.

A call costs its live context, so every wake-up repeats the cost of what the owner still holds. Before yielding to wait and at each phase boundary, a primary or lead checkpoints changed decisions, interfaces, owners and pending items in the [work record](../work/SKILL.md), or in its reply when it cannot write there. Then shed context by whatever the host supports: compaction at any time, or a fresh agent with a [handoff](../handoff/SKILL.md) once no assignment is in flight. A lead whose context is large at a boundary returns the checkpoint and ends its assignment so its owner can assign a fresh lead. The primary proposes a fresh conversation to the user before starting a new phase on a large context. Context is large when its size outweighs what pending decisions need. On a wake-up, act on the event and the checkpoint without rereading settled material.

In managed execution, authorized interim messages can wake a yielded owner before siblings finish, subject to budgets, concurrency and deadlines. The operator's chat resumes only if its host supports that lifecycle.

## Scope ownership

Owners follow the assigned behavior across relevant files. Treat suggested paths as starting points and respect explicit restrictions. If work would cross a boundary or conflict with another writer, pause that part. Give the direct owner the reason and smallest proposed change. Get agreement from the responsible owner and any required permission before proceeding. Continue independent work.

Route feedback through the direct owner. Reports, failures, waiting and requests for help leave ownership intact. Reassigning active work requires explicit authorization and a [handoff](../handoff/SKILL.md) that accounts for existing work and confirms the previous writer has stopped.

Use the executing host's permission channel. State the operation, destination, consequence and reason. Without that channel, send the precise request to your owner and continue independent work. Respect denials. Never switch runtimes to bypass restrictions. Honor user stops immediately.

## Steer and accept

Address user and direct-owner events promptly. Check who owns the remaining work when evidence or scope changes. Extend the existing assignment within your authority or assign uncovered work. Route changes through affected owners and preserve independent work, valid results and approvals. When new evidence contradicts an accepted result, ask that result's owner to reconcile it before reporting it upward or to the user. If your role cannot reach that owner, return the evidence to your direct owner, who asks.

As evidence arrives, notice delays, rework and quality risks. When they matter to the current priority, challenge the suspected cause or proposed fix. Test the smallest authorized adjustment and compare quality and cost before expanding it. Use [audit](../audit/SKILL.md) for deeper diagnosis and [deliberate](../deliberate/SKILL.md) when independent judgment could settle a consequential tradeoff.

When repetition risks waste, assign a small first batch and return findings before continuing. Use direct observations during the attempt. Final usage comes later. Ask the operator for telemetry or evaluations when needed.

After compaction, interruption or resumption, recover the latest decisions, active owners, evidence, pending effects and limits from the work record. Check actual state and reconnect to existing agents before launching more work. Retry only when a change or new evidence justifies it. Save a checkpoint and return unresolved work before limits expire.

Leads integrate worker evidence against local criteria from the recorded checks. Return missing checks and corrections to the same worker with the observed gap and expected result. The primary decides overall acceptance on the integrated evidence and routes integration gaps through the responsible lead.
