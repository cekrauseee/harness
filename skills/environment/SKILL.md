---
name: environment
description: Choose a Harness context, bind its resources, or retire the environment.
---

# Environment

Group resources by the purpose they serve. An environment can span repositories or contain no code. Several environments may share a resource. Changing directories or checkouts alone never selects or creates an environment.

Reuse the established context. To resolve uncertainty, match the task against `environment list` and the relevant `resource list`. Ask only if ambiguity materially changes the work. Pass `--environment ID` before scoped commands or inherit the managed context. There is no global active environment.

For a distinct context, use `environment ensure ID --title TITLE`. Describe its purpose in `environment.md` with `record write` using the [revision](../../docs/records.md#record-operations) from `record read`.

Bind directories, repositories, worktrees, URLs, branches or PRs with `resource add`. Identify owned temporary resources and their associated work. Follow [Git](../git/SKILL.md#worktrees) for worktree creation, placement and registration. Removing a binding leaves the resource intact.

Archive with `environment archive ID` only when no active or unresolved execution remains and worktree areas are empty. Preserve unfinished checkouts during [cleanup](../clean/SKILL.md).
