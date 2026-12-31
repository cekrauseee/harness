---
name: orchestrate
description: Decide what to delegate, choose a model and effort, and integrate isolated assignments or branches led by other agents.
---

# Orchestrate

Keep the user’s goal, shared decisions and acceptance criteria in view. Identify the work that benefits from a fresh context. For each distinct question, weigh the value of isolation or independent judgment against the cost of explaining it and checking the result. Respect the user’s choices and the current host’s delegation policy throughout.

## Shape the work

- **One assignment** works well even on a sequential path. A focused agent can inspect a large trace, test a competing explanation or implement a cohesive change while you reason about the contract. Return only the evidence needed for the next decision.
- **Independent branches** can proceed together when they have clear boundaries. Identify who writes each shared surface. Give a branch the verified output of another once it actually needs that dependency. Avoid parallel edits to the same contract.
- **A lead** owns a question that requires several local decisions or further delegation. Give it authority over a coherent outcome and enough budget to integrate it. Let it choose its contributors and shape its subgraph. A leaf owns a focused result and returns it directly.
- **Direct work** fits steps whose answer is already in context or whose handoff would duplicate the hard part. Use an existing tool for recurring mechanical operations.

For example, on a slow checkout, keep the latency target and correctness contract with the primary agent. An isolated investigator can measure the critical path while a lead examines persistence. That lead may ask two agents to check query volume and cache consistency. The lead resolves their tradeoffs and returns the proposed change with measurements. The primary checks the whole checkout before accepting. Stop expanding the graph when another branch would add little evidence.

## Assign and integrate

Read [model selection](references/models.md) before delegating. Choose provider, model and effort per task, accounting for context transfer, useful concurrency, likely corrections and the owner's return. Preserve enough time and capacity for synthesis. For recurring work, consult relevant category evidence before choosing. Compare the whole cost and time to an accepted answer with doing it directly. Keep evidence and the reason for the choice short. Reconsider the shape of the work when evidence changes.

Give each agent the outcome, relevant inputs, shared interfaces, allowed writes, limits, evidence expected and who accepts the result. Include the user’s language when it would otherwise be lost. State whether further delegation belongs in that scope. Share focused references and relevant observations. Avoid copying the whole parent conversation.

While others work, resolve shared questions, check assumptions or prepare integration. On return, inspect the evidence, test consequential claims and reconcile disagreements. Send a focused correction to the owner when needed. Preserve useful prior work. The primary agent is responsible for the combined result and for explaining limitations to the user.

## Scope ownership

Route feedback through the direct owner. An assigned owner plans, makes local decisions, coordinates any permitted help and resolves corrections within its mandate. Escalate only a question requiring missing context, capability or authority. Retain the rest of the work. Reports and help requests never transfer ownership. Reassignment requires explicit authorization and a handoff that reconciles active work.

When a human decision is required, request it through the executing host’s native channel. Explain the exact operation, destination, consequence and reason. If the agent has no interactive channel, send the request to its owner and continue independent work. Respect a denial. Never switch runtimes to bypass a restriction. Respect a user stop immediately.

## Choose the execution mechanism

Use the host’s native tools when they support the required capability, model, effort, context, permissions and lifecycle. A compatible child model or a graph can use the same host. Keep native identifiers for follow-up and cancellation. Each owner accounts for its own children. Use [session references](../session/SKILL.md) for continuity and evidence when useful.

Use [managed execution](references/managed-execution.md) for a concrete missing capability or an explicit user request for that runtime. State the gap or request before launching. Preserve an existing managed assignment’s identity, required transitions and shared limits. Finish or stop any native help before yielding that assignment.

Use the [develop](references/develop.md) and [review](references/review.md) references for tasks that call for those modular workflows. A single isolated decision needs only its brief and a way to check the result.

## Respond to events

When a deadline approaches, decide what can still finish. Save a useful checkpoint with evidence, outstanding decisions and any active effects. If a tool fails, distinguish a missing capability, a transient failure and a flawed approach. Check what actually happened before retrying. Repeat only with a reason to expect new information or a different outcome. On exhaustion, report the remaining work and its owner.
