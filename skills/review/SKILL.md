---
name: review
description: Independently judge a change against its intended contract and verify authorized corrections.
---

# Review

Derive expected behavior from the current requirements, applicable acceptance criteria and application contracts. Check the implementation and evidence against those expectations, including failure cases, project conventions and interactions across boundaries. A passing suite may encode the wrong expectation.

Define review boundaries by identifiable responsibilities when it aids understanding. Review boundaries can differ from implementation boundaries. If another perspective could change the decision, ask the responsible lead to arrange it through [orchestration](../orchestrate/SKILL.md).

Report actionable findings with a trigger, supported failure and consequence. Separate defects from preferences. For consequential findings, seek evidence that could justify the existing behavior. Before recommending removal, check configuration, dynamic loading, compatibility, consumers and actual regression history.

Keep diagnostic reviews read-only. When fixes are authorized, request or apply the smallest sound correction within scope and [verify the affected behavior](../test/SKILL.md) before closing a finding. Respect iteration limits.

The final reviewer judges the combined behavior and states unresolved risks or missing evidence. Keep review notes in Harness work records.
