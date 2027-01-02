---
name: clean
description: Synchronize the merge target and remove integrated temporary resources after a confirmed merge.
---

# Clean

Cleanup follows each confirmed merge, including a user's merge, without a separate request. It belongs to [the change's lead](../orchestrate/SKILL.md#assign-an-outcome), with the rest of the work after the merge. Match environment bindings against Git and PR state to identify the repository, target, merged head and owned temporary resources. Closure alone does not confirm integration.

## Synchronize the target

Fetch and fast-forward the local target to its remote when possible. Use the primary checkout when available. Preserve local changes and active checkouts. Inspect divergence without resetting. If synchronization must wait, record the pending action and reason in the work record.

## Verify before removal

Existing authorization covers clearly owned, integrated temporary resources. For each branch and worktree, check uncommitted changes, newer commits, active consumers and ongoing executions. Verify integration against the merged PR's recorded head and content, especially after squash or rebase. Names and ancestry alone can mislead. Retain anything still needed or uncertain.

Leave the merged branch and operate from a retained checkout. Remove owned temporary worktrees through Git, then delete integrated local and remote feature branches after reconfirming no newer work. Keep the primary worktree and integration branches. Close obsolete auxiliary PRs where appropriate and preserve integrated PR history.

Remove unused owned artifacts and empty temporary worktree directories. Update Harness bindings through tools only after each corresponding operation succeeds. Preserve decisions for ongoing [work](../work/SKILL.md). Archival is a separate decision.

Report target synchronization, removals and what remains with concrete reasons.
