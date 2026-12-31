---
name: memory
description: Retrieve reusable knowledge, capture a candidate lesson, or consolidate supported claims.
---

# Memory

Keep task progress in [work](../work/SKILL.md). Store reusable knowledge in the relevant environment. Use `--global` only when it applies across environments.

- **Retrieve** with a bounded `memory search --query TERMS`. Search both scopes when relevant. Scan titles and excerpts, then use `record read` selectively. Search candidates explicitly with `--captures` for investigation or synthesis.
- **Capture** a potentially useful preference, decision, recurring failure or finding with `memory capture --title TITLE --text TEXT --source SOURCE`. Preserve evidence and uncertainty. A candidate can wait for review without interrupting current work.
- **Consolidate** when requested. Use [synthesis](references/synthesize.md) to judge what to retain, reconcile or discard. Tools persist the judgment and cannot certify a claim.
