# Harness

A local cognitive runtime for agents working across Codex, Claude Code and other hosts.

```text
Session context → Focused skills → One local CLI
                                  ├── Markdown: context and knowledge
                                  └── SQLite: session references, observations and managed runs
```

The primary agent works with the user on the goal and technical tradeoffs, [assigns execution](docs/execution.md) to scoped owners by default and judges the combined evidence before answering. One owner can carry a change from investigation through authorized delivery.

The host owns conversation history and resumption. Harness links native sessions, delivers assignments and final replies, and keeps local measurements and [evaluation cases](docs/evaluations.md). [Runtime adapters](docs/adapters.md) let another host join the same process.

Harness keeps durable knowledge outside application repositories. Environments group resources; work records preserve continuity without requiring a plan or lifecycle. Memory separates permissive capture from agent-led synthesis. Agent coordination prefers the current host's native tools; Harness-managed execution covers cross-host work and missing native capabilities with explicit model choices and finite limits. Session hooks supply context without adding instructions to the host's global files.

## Install

For **Codex CLI and local ChatGPT desktop**, add the marketplace and install the plugin:

```sh
codex plugin marketplace add cekrauseee/marketplace
codex plugin add harness@marketplace
```

Start a new session. In ChatGPT desktop, restart the app if the marketplace does not appear, open Plugins, and select Harness from `marketplace`. Use its setup skill to prepare the host integration; the agent runs the tool. Codex setup registers the two Harness hooks in `~/.codex/hooks.json`. Review those commands in `/hooks` or desktop hook settings before they can run.

For **Claude Code**:

```sh
claude plugin marketplace add cekrauseee/marketplace
claude plugin install harness@marketplace
```

On macOS or Linux, run the setup skill after installation. The first build needs Rust 1.89+, Cargo, a C compiler for bundled SQLite and access to the locked dependencies. Subsequent commands use the compiled binary. Provider CLIs are optional until a workflow uses them and require their own authentication. This is a local marketplace plugin, not a claim of listing in the universal public directory. Cloud-orchestrated ChatGPT Work cannot run these local hooks.

See [installation](docs/installation.md) for setup, supported surfaces, updates, and prerequisites.

## Use

The installed entry point is `~/.harness/bin/harness`. Add that directory to your shell's `PATH` if you want the short `harness` command. The examples below use that short name.

```sh
harness environment ensure storefront --title Storefront
harness --environment storefront resource add app --kind repository --location /path/to/storefront
harness --environment storefront work create checkout --title Checkout --purpose 'Improve checkout reliability.'
harness --environment storefront memory capture --title 'Checkout timeout' --text 'Investigate bounded retries.' --source 'Endpoint investigation'
```

Use `--json` before a command for compact agent-readable output. Tools prepare missing data when required; they do not invent environments from working directories.

| Area | Capabilities |
| --- | --- |
| Context | Environments, scoped resources, small or continuous work, revision-aware Markdown records. |
| Memory | Global/environment capture, selective textual retrieval, agent-led consolidation. |
| Orchestration | Independent assignments, nested leads, shared results, model and effort choices, optional saved workflows. |
| Execution | Shared budgets, deadline warnings, explicit corrections and retries, cancellation, recovery. |
| Evidence | Native session references, local tool and model measurements with coverage, reproducible behavioral trials. |
| Communication | Persistent messages, lifecycle notifications, explicit reading and acknowledgment. |
| Guidance | Setup, context, planning, implementation, review, testing, Git, documentation, cleanup, orchestration, deliberation, handoff, session analysis, audits and evaluations. |

## Learn from a session

Keep history in its native host. Link a known session to the selected work, inspect measured activity and prepare an isolated scenario when a failure recurs.

```sh
harness --environment storefront --work checkout session link --host claude --native-id NATIVE_ID
harness --environment storefront --work checkout telemetry summary
harness --environment storefront --work checkout eval prepare deadline --variant baseline --conditions 'Simulated host, fixed model and effort'
```

A link does not import earlier activity. New managed runs request native persistence by default. Use `run start --ephemeral` to omit native history and references for that execution. Automatic tool observations require a trusted hook and a linked session or explicitly selected environment.

For recurring tasks, use `harness --environment storefront eval evidence trace-review --brief` to inspect observed quality, cost per passing trial, elapsed time and reviewed findings. Compare direct work, one delegated assignment and a graph on matched cases. Include failed attempts and coordination. Attribute evaluation separately. Use the results to size assignments and choose models and effort.

## Documentation

- [Sessions and telemetry](docs/sessions.md) covers host history, attribution and measurement gaps.
- [Behavioral evaluations](docs/evaluations.md) explains scenarios, measured comparisons and how to capture a reusable lesson.
- [Tools](docs/tools.md): command contracts and examples.
- [Records](docs/records.md): layout, scope, formatting, and concurrent updates.
- [Execution](docs/execution.md): graph configuration, decisions, budgets, messages, and recovery.
- [Architecture](docs/architecture.md): module responsibilities and extension points.
- [Writing guidance](docs/writing.md): concise, model-independent skill design.
- [Contributing](CONTRIBUTING.md): local development and validation.
