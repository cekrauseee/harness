---
name: test
description: Verify software contracts and critical invariants with risk-based tests and project checks.
---

# Test

Choose the boundary that exposes a meaningful failure. For an API, check requests, responses and observable effects. Exercise critical internal logic directly when a pure function or invariant gives stronger evidence. Automate critical frontend behavior where useful. An ordinary visual change may need only a focused visual check alongside required project checks.

Prefer real databases and services in isolation with controlled representative data and repeatable setup and cleanup. Exercise actual persistence and interactions. If a real dependency is impractical, use a test double and identify what remains unverified.

Write a failing test first when it clarifies the contract or reproduces a defect. Implement first when it resolves uncertainty more effectively. Avoid artificial coverage targets and tests that mirror implementation.

Run project-required checks. Broaden coverage when dependencies, failures or risk justify it. Rerun affected checks after a fix. Distinguish product failures from missing prerequisites. Investigate repeated failures before retrying, escalate blockers within execution limits and repeat passing runs only for a reason.

Report what the evidence establishes and what remains untested. Checks can support implementation or [review](../review/SKILL.md) without a separate workflow. Use an [audit](../audit/SKILL.md) before cutting flaky or costly coverage and an [evaluation](../evaluate/SKILL.md) for recurring agent mistakes alongside any software regression test.
