# Writing guidance

Write each skill around the decision it helps an agent make. Name the outcome in the description so the agent can distinguish neighboring skills before reading their bodies. For example, finding a slow operation, choosing a fix and comparing alternatives can involve the same trace. Each calls for different evidence.

Keep shared obligations in global guidance. Put the decision, scope, authority and evidence of completion in the skill. Link detailed examples and procedures where a specific condition makes them useful. State which steps are required and when. An example should resolve an ambiguity without turning one approach into a mandatory workflow.

Describe [model selection](execution.md#model-selection) by the judgment involved. Require the delegating agent to set an explicit host-effective model and effort for every assignment. Use the lightest reliable settings for trivial work and preserve strong reasoning for consequential decisions. Effort labels vary across providers. Separate the agent's intended behavior from settings the host exposes and limits the runtime enforces.

Keep completion criteria and useful state explicit so an agent can continue the requested work without repeating permission questions or reconstructing everything after compaction. Preserve uncertainty and unresolved decisions. Try similar requests with different intended outcomes. Check which guidance the agent used, how it acted and what evidence supported the result. See [behavioral evaluations](evaluations.md).

## Delegation briefs

Write for the agent that will act. The primary keeps the user conversation and final synthesis, the lead directs, integrates and may deliver the verified result when authorized, and workers execute within their briefs. Harness uses English between agents regardless of the user's language. Preserve literal source text and localized deliverables.

[Anthropic's research team](https://www.anthropic.com/research/multi-agent-research-system) observed duplicate work and gaps when assignments were vague. Name the outcome, useful sources, boundaries and evidence to return. Include [enough context](https://www.anthropic.com/research/effective-context-engineering-for-ai-agents) to make the next decision while leaving the method open. The [checkout example](execution.md#native-briefs) shows how a correction can build on a valid result.
