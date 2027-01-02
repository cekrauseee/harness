---
name: git
description: Prepare change branches, worktrees, commits, pull requests and versioned releases.
---

# Git

Follow repository conventions and the user's authorization. Preserve unrelated changes. Keep Harness resource bindings for the repository, branch, PR and owned temporary worktrees through delivery and cleanup. Maintain unversioned state through its own tools.

## Pull requests

Deliver every repository change through a PR, including small fixes, documentation and configuration. Work on a change branch. Open a draft at the first coherent commit and update it throughout continuous work.

Group one coherent outcome per PR. Reuse the open PR for steps toward that outcome. Separate independent contexts even within one conversation. When scope changes, reassess the grouping and replace outdated titles and descriptions. These are routine decisions within authorized delivery.

Mark ready once the agreed change and required checks are complete. Readiness grants no merge authority. After a confirmed merge, the change's lead [synchronizes and cleans](../clean/SKILL.md). Start the next delivery from the updated target on a new branch and PR, even if the work record continues.

## Worktrees

Prefer the existing primary checkout on the current change branch. Switch branches there for sequential work when clean and available. Create a linked worktree only on user request or when concurrent work would conflict. An open PR or inactive branch alone does not establish concurrency.

For an additional checkout, resolve the selected environment, repository resource and effective root from `doctor` under the current `--root` or `HARNESS_ROOT`. Use Git to create it only at `<root>/environments/<environment>/code/repositories/<repository-resource>/worktrees/<checkout>` with a unique checkout ID.

Register the actual path with `resource add ID --kind worktree --owned --location PATH`, associating the work when applicable. Record the repository, branch and PR relationship in the work context. Keep durable context outside [checkout directories](../../docs/records.md#temporary-worktrees). Leave the primary checkout in place and existing registered worktrees at their locations until normal cleanup.

## Commits and review

Verify Git's effective author and committer before committing. Use established repository or account evidence for the user's identity. Apply any correction in repository-local configuration. Never invent attribution or rely on provider defaults.

Use Conventional Commits with product scope, such as branch `feat/auth/refresh-session` and commit or PR title `feat(auth): refresh expired sessions`. Inspect staged changes and public text. Exclude generated-by notices, automatic coauthor trailers, internal plans, task IDs, agent topology and conversational history.

Describe the problem and delivered behavior, relevant interface, data, compatibility or deployment changes, verification and material limits. Scale to the change, respect the PR template and use actual newlines or body files.

## Versions and releases

Each version made available needs a tag at its validated commit, a release record with [notes](../document/SKILL.md#release-notes) and traceability to the artifact or deployment. Several PRs may compose one release. Follow project cadence and [release guidance](references/releases.md) for version selection, publication, distribution and activation checks.
