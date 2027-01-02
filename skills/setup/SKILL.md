---
name: setup
description: Install, upgrade or repair the local Harness launcher and host hooks.
---

# Setup

Ordinary record operations prepare their own storage. For host integration, use the [installed plugin](../../docs/installation.md#marketplace-commands) and run setup for every installed host from [one chosen copy](../../docs/installation.md#choose-the-copy-that-runs-setup), which may not be the one containing this skill. The first build needs Rust 1.89+, Cargo, a C compiler and the locked crates. Run setup before relying on hooks so callbacks avoid cold builds.

Check the intended host directory first. Setup defaults to `~/.codex` or `~/.claude` and ignores `CODEX_HOME`. For an alternate `.codex` or `.claude` directory, pass its parent as `--host-home DIRECTORY`. If `CODEX_HOME` has another directory name, inspect its hook file and report the mismatch. Avoid changing a different installation.

From that copy's root run `bin/harness setup --host codex` for local Codex or ChatGPT, or `bin/harness setup --host claude` for Claude Code. Existing authorization covers routine idempotent preparation.

Setup points `~/.harness/bin/harness` at the installation running it ([session start only repairs it](../../docs/installation.md#runtime-and-setup)), disables native memory for that host and preserves unrelated settings. It removes legacy Harness instruction blocks and deletes files left with only whitespace. Context comes from session start. Setup creates neither global instruction files nor environments.

## Verify integration

Use `harness doctor` for prerequisites. `prepared` only confirms a local configuration file. From the project directory, run `harness --json doctor --host codex` or `harness --json doctor --host claude` and [check each event](../../docs/installation.md#verify-hooks). Codex inspection follows the active home, including `CODEX_HOME`. Compare it with the `hook_file` returned by setup. App-server startup can initialize native caches and metadata. Claude Code uses bundled hooks including `PostToolUseFailure`. Verify activation and trust in Claude Code and reinstall the plugin to restore missing bundled files.

Report definitions, native registration, enablement and trust separately. An enabled Codex hook can still be `modified` or `untrusted`. The user reviews exact commands in `/hooks` or host settings. Never alter trust records or bypass review. If native inspection fails, report the unknowns and the appropriate manual check.

After a fresh session and tool use, compare `last_callback` times and versions for `SessionStart` and `PostToolUse`. Report any restart or verification still needed. Historical or manual callbacks cannot establish current instruction delivery or model behavior.

## Upgrade

Upgrade only when the user asked for it or the authorized outcome requires it. Install an unmerged revision only on the user's explicit request. Otherwise report the upgrade as pending.

Keep the old installation available until its managed runs finish. Follow [updates](../../docs/installation.md#updates) for each installed host, run setup from [one copy of the new installation](../../docs/installation.md#choose-the-copy-that-runs-setup) to select it and repair registrations without duplication, then reopen sessions. For unreleased revisions, use [local snapshots](../../docs/installation.md#local-snapshots).

Inspect `config show`. If obsolete `profiles` or `defaults` remain, remove only those fields from a copy of settings and apply `config write --file FILE --revision HASH`. Preserve limits and unrelated settings. Choose models per assignment. Adapt legacy workflows only for new executions.
