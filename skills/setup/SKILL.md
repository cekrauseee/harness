---
name: setup
description: Install, upgrade or repair the local Harness launcher and host hooks.
---

# Setup

Ordinary record operations prepare their own storage. For host integration, use the [installed plugin](../../docs/installation.md#marketplace-commands) two directories above this skill. The first build needs Rust 1.89+, Cargo, a C compiler and the locked crates. Run setup before relying on hooks so callbacks avoid cold builds.

From the plugin root run `bin/harness setup --host codex` for local Codex or ChatGPT, or `bin/harness setup --host claude` for Claude Code. Existing authorization covers routine idempotent preparation.

Setup prepares `~/.harness/bin/harness`, disables native memory for that host and preserves unrelated settings. It removes legacy Harness instruction blocks and deletes files left with only whitespace. Context comes from session start. Setup creates neither global instruction files nor environments.

## Verify integration

Use `harness doctor` for prerequisites. Check the native hook list for `SessionStart` and `PostToolUse`. Codex setup returns the registered `hook_file`. Claude Code uses bundled hooks including `PostToolUseFailure`.

Check registration, trust and actual execution separately. The user reviews exact hook commands in host settings. Never alter trust records or bypass review. Report missing prerequisites, pending trust, provider login or restart precisely.

## Upgrade

Keep the old installation available until its managed runs finish. Follow [updates](../../docs/installation.md#updates) for each installed host, rerun setup to refresh the launcher and repair registrations without duplication, then reopen sessions.

Inspect `config show`. If obsolete `profiles` or `defaults` remain, remove only those fields from a copy of settings and apply `config write --file FILE --revision HASH`. Preserve limits and unrelated settings. Choose models per assignment. Adapt legacy workflows only for new executions.
