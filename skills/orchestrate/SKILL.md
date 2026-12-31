---
name: orchestrate
description: Keep the primary focused on the user and technical decisions, assign execution to scoped owners, choose models and effort, and assess results.
---

# Orchestrate

The top-level primary collaborates with the user and owns the technical outcome. Handle conversation, clarification and decisions directly. Interpret what success means, make or surface consequential tradeoffs, and define the shared interfaces and evidence needed for acceptance.

When another agent delegates work to you, carry it out and report evidence to that agent. Even when you inherit the primary's instructions, follow your assigned role. A leaf executes directly. A lead may subdivide within its authority and remains responsible for local decisions, corrections and integration.

## Shape the work

- As the top-level primary, assign all separable operational work by default. One owner often suffices, even for a small task or a sequence spanning investigation, implementation, checks, repairs and authorized delivery.
- Split independent branches when concurrency or a second judgment earns the extra handoff. Give each shared surface one writer. Pass verified outputs to dependent owners as needed.
- If the user or host bars delegation, a required capability is unavailable or a real limit prevents assignment, name the constraint and keep direct execution to the smallest authorized scope. Respect stops and approval boundaries.

For a slow checkout, agree on the latency target and the payment guarantees with the user. Give one owner the trace, permitted code areas and expected measurements. Have it diagnose, patch and check the change. If a speedup depends on relaxing a guarantee, settle that decision before the owner proceeds.

## Assign and integrate

Read [model selection](references/models.md) before delegating. Choose the agent, provider, model and effort for each assignment within user and host constraints. Consult relevant category evidence for recurring work. Budget for context transfer, corrections and integration.

Turn the user's request into a brief with the outcome, relevant inputs, interfaces, allowed writes, limits, expected evidence and who accepts the result. Specify whether further delegation is authorized. Preserve the user's constraints and language without forwarding the raw prompt.

As primary, answer the user's questions without waiting for an owner's report. Distinguish what you know from what still needs checking. Explain consequential tradeoffs with a recommendation and its practical impact. Skip step-by-step updates and repeated approval requests for routine authorized work. Steer affected owners when the user changes direction. Avoid repeating their investigation or checks in parallel.

Inspect the evidence against the acceptance criteria, especially across boundaries. Reconcile conflicting results and route missing checks or corrections to the responsible owner. Decide whether the combined outcome holds and explain your conclusion, tradeoffs and remaining limitations in your own words.

## Scope ownership

Route feedback through the direct owner. An assigned owner plans, makes local decisions, coordinates any permitted help and resolves corrections within its mandate. Escalate only a question requiring missing context, capability or authority. Retain the rest of the work. Reports and help requests never transfer ownership. Reassignment requires explicit authorization and a handoff that reconciles active work.

When a human decision is required, request it through the executing host’s native channel. Explain the exact operation, destination, consequence and reason. If the agent has no interactive channel, send the request to its owner and continue independent work. Respect a denial. Never switch runtimes to bypass a restriction. Respect a user stop immediately.

## Choose the execution mechanism

Use the host’s native tools when they support the required capability, model, effort, context, permissions and lifecycle. A compatible child model or a graph can use the same host. Keep native identifiers for follow-up and cancellation. Each owner accounts for its own children. Use [session references](../session/SKILL.md) for continuity and evidence when useful.

Use [managed execution](references/managed-execution.md) for a concrete missing capability or an explicit user request for that runtime. State the gap or request before launching. Preserve an existing managed assignment’s identity, required transitions and shared limits. Finish or stop any native help before yielding that assignment.

Use the [develop](references/develop.md) and [review](references/review.md) references for tasks that call for those modular workflows. A single isolated decision needs only its brief and a way to check the result.

## Respond to events

When a deadline approaches, decide what can still finish. Save a useful checkpoint with evidence, outstanding decisions and any active effects. If a tool fails, distinguish a missing capability, a transient failure and a flawed approach. Check what actually happened before retrying. Repeat only with a reason to expect new information or a different outcome. On exhaustion, report the remaining work and its owner.
