# Installation

## Supported surfaces

| Surface | Support |
| --- | --- |
| Codex CLI | Local marketplace, skills, CLI, and trusted lifecycle hooks. |
| Local ChatGPT desktop / Codex desktop | The same local marketplace and executable environment; availability follows the selected local host. |
| Claude Code | Compatibility manifest, skills, CLI, and native lifecycle hooks. |
| Cloud-orchestrated ChatGPT Work | Local CLI and plugin hooks are not deployed or supported by this package. |
| Windows | Not supported by the POSIX process supervisor in this version. |

GitHub distribution does not automatically publish a plugin to the universal public directory. Native authentication, hook trust, and managed host policy remain in effect.

## Marketplace commands

Codex CLI and the local ChatGPT desktop installation share marketplace configuration:

```sh
codex plugin marketplace add cekrauseee/marketplace
codex plugin add harness@marketplace
```

Open a new Codex session. For ChatGPT desktop, restart the app if needed and open Plugins → marketplace → Harness. Run the plugin's setup action. There is no separate `chatgpt plugin install` command advertised by this package.

Claude Code:

```sh
claude plugin marketplace add cekrauseee/marketplace
claude plugin install harness@marketplace
```

Restart the session after installation. Review the hook definitions when the host asks for trust; installation alone does not grant it.

## Runtime and setup

Install Rust 1.89 or newer with Cargo and a C compiler for bundled SQLite. Run setup from the installed plugin. The launcher builds the locked release binary on first use. The build needs access to the locked crates or a populated Cargo cache. The default build directory is `<plugin-root>/target`. Set `CARGO_TARGET_DIR` to a writable, persistent directory specific to this plugin version if necessary. Hooks return an empty response until the binary exists so a cold build cannot consume a host callback timeout.

The setup skill resolves the installed plugin root and runs one of the following, where `<plugin-root>` is the copy chosen under [Choose the copy that runs setup](#choose-the-copy-that-runs-setup):

```sh
<plugin-root>/bin/harness setup --host codex
<plugin-root>/bin/harness setup --host claude
```

Setup creates the data root, shared launcher, and operational database, and disables native memory for the selected host. Harness instructions are injected by `SessionStart`; managed participant prompts receive them directly. Setup does not create or populate global instruction files. For Codex and local ChatGPT, it also registers `SessionStart` and `PostToolUse` in `~/.codex/hooks.json`. These hooks call the shared launcher, so their command remains stable across plugin updates. Setup preserves unrelated hooks and configuration. It does not create an environment, install provider CLIs, log into accounts, or bypass native hook trust.

During migration, setup removes the legacy Harness block from the selected host's global instruction file (`~/.codex/AGENTS.md` or `~/.claude/CLAUDE.md`). Content outside the owned markers is preserved. A file containing only that block and whitespace is removed; an absent file stays absent. Malformed blocks are reported without modifying the instruction file. Personalization belongs in Harness context and skills.

After Codex setup, open `/hooks` in the CLI or the desktop hook settings and review the two Harness commands. Registration and approval are separate: a discovered hook can remain untrusted and will not run until approved. Claude Code uses the hooks bundled in its compatibility manifest. Harness deliberately uses one hook source per host to avoid duplicate execution.

The `codex` target serves local Codex and ChatGPT runtime configuration. The `claude` target also clears automatic commit/PR attribution. Data operations can prepare their own missing storage without requiring a manual initialization request.

Setup writes to `~/.codex` or `~/.claude` by default and ignores `CODEX_HOME`. The optional `--host-home DIRECTORY` names the **parent** of the host directory. For example, if `CODEX_HOME=/work/profile/.codex`, use `setup --host codex --host-home /work/profile`. If the active Codex directory has another name, setup cannot target it directly. Check the intended installation and its `hooks.json` before making changes.

`HARNESS_ROOT` selects another data root. The shared launcher points directly to the compiled executable.

The shared launcher, `<data root>/bin/harness`, names one plugin installation. That installation is the active one: Codex hooks and the `harness` command run it, while Claude Code hooks run their own. Setup selects the installation running it, and restoring a saved launcher also counts as a selection. Both hosts share the launcher, so the last selection decides. An ordinary `SessionStart` only repairs: it writes the launcher, naming its own installation, when the launcher is missing, names no executable file to run, or names a plugin root that lacks `instructions/global.md`. A launcher that Harness does not manage is never replaced.

### Choose the copy that runs setup

An installation can have several copies: a host can keep its own in a cache, and a local marketplace also has a source copy, which Claude Code runs directly. Run setup for every installed host from the same copy. `--host` selects the configuration to update, not the copy, and the last run decides which copy the shared launcher names.

| Marketplace | Run setup from |
| --- | --- |
| Local | The source, `<marketplace>/plugins/harness`. Upgrading or removing the plugin in a host leaves it in place. |
| Published, Harness installed in Claude Code | The Claude Code cache, `~/.claude/plugins/cache/marketplace/harness/<version>`. |
| Published, Harness only in Codex | The Codex cache, `~/.codex/plugins/cache/marketplace/harness/<version>`. |

Keep the chosen copy for as long as the launcher names it. Codex deletes or replaces its cached copy when it upgrades a Git marketplace, and can do so on its own at startup. Claude Code deletes a replaced version after a grace period, even if the launcher still names it. Rerun setup after every upgrade of a published installation.

When the named copy is gone, `harness` and the Codex hooks fail, so new Codex sessions start without Harness instructions. A new Claude Code session repairs the launcher, naming the copy Claude Code runs, if that copy is built. With a local marketplace that copy is the source, so if the source is gone, restore it or install another copy. In other cases, rerun setup from a remaining copy. To see which copy the launcher names, run:

```sh
grep -E 'PLUGIN_ROOT=|^exec ' ~/.harness/bin/harness
```

## Verify hooks

`harness doctor` checks local prerequisites without starting a host. `prepared` means the selected root contains `config.json`. To inspect hooks, run the applicable command as the operator in the project directory. Use `~/.harness/bin/harness` if the shared launcher is outside `PATH`.

```sh
harness --json doctor --host codex
harness --json doctor --host claude
```

Read `data.hooks.events` separately for `SessionStart` and `PostToolUse`. Claude also includes `PostToolUseFailure`. A successful diagnostic can report missing, disabled or untrusted hooks.

- `defined` checks the exact command in `data.hooks.definition_source`. Codex inspection follows `$CODEX_HOME/hooks.json` or `~/.codex/hooks.json`. Confirm the setup target above before repairing a missing definition. For Claude, reinstall the plugin to restore a missing bundled launcher or hook file.
- `registration` reports whether Codex lists the matching user command for this directory. `enabled` and `trust` are independent. Even an enabled hook can be `modified` or `untrusted`. Review the exact command in `/hooks` or desktop settings. The user decides whether to trust it. If multiple copies are listed, review them individually.
- `last_callback` gives the UTC time and Harness version of the most recent recorded ordinary invocation. Open a new session and use a tool, then rerun the diagnostic and check whether both times advanced. Manual invocations also count. An earlier callback can predate an update or trust change. It cannot establish that this session received instructions or that a model followed them.

When the Codex home exists, Harness uses `codex app-server --stdio` to request `hooks/list`. It starts no conversation, calls no model and requests no trust changes. The check uses temporary SQLite storage and logs. If native history directories may exist, Codex first prepares that storage in an empty temporary profile to avoid indexing real history. Preparation and discovery share a three-second deadline. Replies are limited to 1 MiB.

Only the active profile supplies hook settings and trust. Codex startup may initialize path aliases, system skills, plugin caches and installation metadata there. To avoid starting the host, use bare `harness doctor`.

Unknown or null fields indicate unavailable evidence. If native inspection is skipped, fails or times out, confirm the active Codex home and check `/hooks`. For Claude, inspect plugin activation, registration and trust in Claude Code.

Successful ordinary callbacks with `--host codex` or `--host claude` replace one small file per host and event under `<root>/.runtime/hooks/`. This best-effort cache contains only a timestamp and version. It requires no environment or session link, and stores no identifiers, prompts, tool details or transcript paths. Managed participants use a separate prompt and do not update these files. See [sessions and telemetry](sessions.md) for separately scoped observations.

## Local snapshots

To run an unreleased revision, such as the current `main`, install a Git archive of it as a local marketplace. Run this from the root of a clone of the repository. Omit the commands of a host you do not use.

```sh
git fetch origin
revision=$(git rev-parse --short=12 origin/main)
name=harness-local-$revision
marketplace=~/.local/share/harness/marketplaces/$name
mkdir -p "$marketplace/.claude-plugin" "$marketplace/plugins/harness"
git archive "$revision" | tar -x -C "$marketplace/plugins/harness"
cat > "$marketplace/.claude-plugin/marketplace.json" <<EOF
{
  "name": "$name",
  "owner": { "name": "Local" },
  "plugins": [{ "name": "harness", "source": "./plugins/harness" }]
}
EOF
"$marketplace/plugins/harness/bin/harness" --version

claude plugin marketplace add "$marketplace"
claude plugin install "harness@$name"
codex plugin marketplace add "$marketplace"
codex plugin add "harness@$name"

"$marketplace/plugins/harness/bin/harness" setup --host claude
"$marketplace/plugins/harness/bin/harness" setup --host codex
```

Both hosts read this catalog. The `--version` call builds the executable, so the hooks work from the first session. If you set `CARGO_TARGET_DIR`, use a separate directory for each revision, because an existing executable there is reused. Use a new marketplace name for each revision, because snapshots can share a version number and a host may keep its cached copy of the same version.

Then turn off the previous installation so that its skills and hooks do not load twice. In Claude Code, run `claude plugin disable harness@<previous-marketplace>`. The Codex CLI can only remove a plugin, which deletes its cached copy: once the sessions and managed runs using it have ended, run `codex plugin remove harness@<previous-marketplace>`. The source of a local marketplace stays, so that version can be added again. Reopen sessions and follow the remaining checks under [Updates](#updates).

## Updates

For the development version, finish or stop outstanding managed runs before switching executables. Keep the old installation available until their supervisors exit. Rerun setup for each installed host and review the updated hook commands. The Rust runtime reads the existing Markdown, configuration and version 1 SQLite data in place. It can extract a final reply from an older attempt log and leaves those files untouched. New attempts create no transport logs. Codex setup upgrades the previous Harness command in place. Claude Code also includes `PostToolUseFailure`. Reopen the host session to load the new instructions. The operational database gains session tables on first use. Existing execution definitions and previously ephemeral runs retain their behavior. New managed executions permit native session persistence unless started with `--ephemeral`. Native history and the host's automatic memory are separate settings. See [sessions and telemetry](sessions.md) before linking sensitive work.

Version 0.1.0 adds explicit acceptance and versioned-release guidance: applicable documentation, DX, and CI requirements are completion criteria, and publication includes a validated source tag, release record, and verified distribution. Native coordination is required when it supports the assignment; managed execution requires a concrete capability gap or an explicit request. These are guidance changes, not a new orchestration backend. Existing records and configuration remain compatible. Refresh the plugin and rerun setup for each installed host, then start a new session to load the updated guidance.

Version 0.0.6 clarifies simple complete implementation, development readiness, shared local/remote CI checks, and testing with real isolated dependencies. Delivery guidance keeps PR metadata aligned with evolving scope and carries authorized work through the intended usable outcome. It also includes the [full-access launch policy](execution.md#managed-runtime) for managed providers. Refresh the plugin and rerun setup for each installed host, then start a new session to load the updated guidance. Existing records and configuration remain compatible.

Version 0.0.5 adds scoped orchestration ownership, concise visual communication with concrete justification, and PR-based delivery and cleanup guidance. New linked worktrees use the environment's `code/repositories/<repository-resource>/worktrees/<checkout>` area. Record operations exclude checkout files, and environment archival requires that area to be empty after Git cleanup. Existing resource and work record formats remain compatible; existing checkouts can remain at their registered locations. See the [record layout](records.md#temporary-worktrees). Refresh the plugin and rerun setup for each installed host, then start a new session to load the updated instructions.

Version 0.0.4 prefers native agent coordination when the host can honor the assignment. Managed execution remains available for cross-host work and missing capabilities. Setup removes legacy Harness blocks from global instruction files; session hooks and managed prompts supply the context. Rerun setup for each installed host after upgrading, then start a new session to load the updated guidance.

Version 0.0.3 makes Codex hook registration an explicit setup operation. Rerun setup from the updated plugin to repair existing installations where bundled hooks were not discovered. The tool returns `hook_file` with the native file it updated. Existing unrelated hooks retain their positions and settings; malformed hook files are reported without being replaced.

Refresh the marketplace and reinstall the current plugin through the host:

```sh
codex plugin marketplace upgrade marketplace
codex plugin add harness@marketplace
```

The Codex upgrade removes the previous cached version, so managed runs using it must finish first.

For Claude Code, use `claude plugin marketplace update marketplace` followed by `claude plugin update harness@marketplace`. Restart the session and run setup for each installed host from [one copy of the new installation](#choose-the-copy-that-runs-setup), as `<plugin-root>/bin/harness setup --host ...`, to select it and remove legacy global instruction blocks. Upgrading a plugin does not move the launcher. Running setup through the shared launcher only reselects the current installation. The installed plugin supplies context through its hook or managed prompt. Harness data stays in its own root. Stop managed runs before removing a plugin version they are executing.

To roll back, enable the previous version in each host, run that version's `bin/harness setup --host ...` from [one copy of it](#choose-the-copy-that-runs-setup), and reopen sessions. Putting back a saved copy of the launcher is enough only when that version uses the same Codex hook command. v0.1.0 and earlier reject `--host`, so run their setup, then remove the Harness entries ending in `hook --host codex` from `~/.codex/hooks.json` and review the remaining Harness commands in `/hooks`.

Sessions opened on v0.1.0 or earlier, or on a development build from before session start kept the selection, still rewrite the launcher when they start, resume, clear or compact. The newer installation does not undo this, because it looks like a deliberate rollback. Builds of 0.1.0 report the same version, so identify an installation by its plugin directory. After upgrading and running setup, finish or reopen those sessions, then [check which copy the launcher names](#choose-the-copy-that-runs-setup). If it names the old directory, rerun setup from the new one. Those sessions keep working meanwhile, and once the last one is closed, only setup or a restored launcher moves a working selection. While they run, do not delete the old installation or lock the launcher against them. Removing its write permission does not stop the rewrite, which is a rename, and locking the file or its directory makes those sessions lose their instructions.

Version 0.0.2 replaces named model profiles with explicit choices for each assignment. During an upgrade from 0.0.1, use `config show` and `config write --file FILE --revision HASH` to remove the obsolete `profiles` and `defaults` fields while preserving operational limits and unrelated settings. They remain readable but are never used to select models. No database conversion is required; existing executions retain their frozen choices.

Saved workflows using `profile` must be updated with a `selection` containing `provider`, `model`, `effort`, and `reason` for every node and integration coordinator before a new launch. New workflows start with `workflow template`; complete the choices and persist the definition with `workflow create ID --file FILE`. Direct `run start` and `run spawn` use the equivalent flags. See [execution](execution.md).

## Sources

The installation surface follows the official [plugin packaging guide](https://developers.openai.com/plugins/build/plugins), [Codex developer commands](https://learn.chatgpt.com/docs/developer-commands), and [Claude marketplace documentation](https://code.claude.com/docs/en/plugin-marketplaces). Hook support is described in [ChatGPT and Codex plugins](https://learn.chatgpt.com/docs/plugins) and the [Codex hook reference](https://learn.chatgpt.com/docs/hooks).
