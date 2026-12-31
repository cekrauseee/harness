# Architecture

The primary agent works with the user on the goal and consequential tradeoffs. By default it assigns separable execution to scoped owners, chooses models and effort, and evaluates the combined evidence. Each owner executes its assignment and a lead may coordinate further work within its mandate. The runtime handles repeatable operations such as binding identities, delivering notices, preserving observations and stopping owned processes when finite limits expire.

The same decision process applies to native and managed execution. A native session reference is evidence of a relationship. A managed participant also has a lifecycle controlled by the local supervisor. No policy engine selects models or retries work based on telemetry.

Harness separates cognitive guidance, persistent human context, and mechanical execution. The public CLI is the stable boundary agents use; internal modules can evolve without spreading storage knowledge into every skill.

Native agent coordination stays with the current host when its capabilities meet the assignment. Harness supplies managed execution for cross-host work or missing native capabilities. Persistent work records are independent of that choice; process supervision covers only Harness-managed participants and processes.

## Repository layout

The repository root is the plugin package. Both [Codex](../plugin.json) and [Claude Code](../.claude-plugin/plugin.json) discover resources relative to that root. Keeping `bin/harness`, `hooks/`, `skills/`, `instructions/` and `docs/` there preserves launcher commands, hook paths and references from installed skills.

| Location | Responsibility |
| --- | --- |
| `apps/cli/` | Rust binary and integration tests. The root Cargo workspace owns the lockfile and build output. |
| [`apps/web/`](../apps/web/README.md) | The interactive site explains agent decisions independently of the CLI and local user data. |
| `packages/brand/` | The [brand guide](../packages/brand/README.md) and original marks. The README references these files directly and the site build copies them into its output. |

For development, pnpm links workspace packages and Turborepo schedules tasks. The plugin builds directly with Cargo. See [Contributing](../CONTRIBUTING.md) for workspace commands.

## Runtime modules

| Module | Ownership |
| --- | --- |
| `main`, `presentation` | Argument and result contracts, concise human output, structured agent output. |
| `config`, `setup` | Operational settings, idempotent storage preparation, owned host integration. |
| `providers::Selection` | Validate and expose an agent's explicit model choice without choosing or ranking models. |
| `files`, `context` | Scoped resources and Markdown, optimistic revisions, textual retrieval. |
| `db`, `access` | Operational transactions and managed participant identity/scope checks. |
| `workflows`, `runs`, `delegation` | Saved graphs, dynamic assignments, result visibility, decisions, ownership and shared limits. |
| `sessions`, `telemetry` | Local references to native sessions, explicit ownership links, measured observations and coverage. |
| `evaluations` | Frozen cases, scoped turn and run observations, matched quality and cost comparisons, and evidence-backed memory candidates. |
| `processes`, `providers` | Local supervision, process-group cleanup, CLI transport adapters. |
| `messages`, `hooks` | Durable communication, receipts, lifecycle notification. |

One Rust binary handles the CLI, hooks, supervisor and process guard. `bin/harness` bootstraps the locked build. The installed launcher points at the executable and the plugin resources. SQLite is bundled. There is no persistent service or provider SDK.

The host owns transcripts and native continuation. An assignment stores a bounded brief, context references and the owner's model decision. An [adapter](adapters.md) streams events into memory. The first valid session identifier can be linked while work runs. The final reply becomes a message addressed to the owner. `run result` reads that message by attempt, so handoff and retrieval use one copy. Numeric usage, decisions, and receipts are operational evidence. The next owner can request a specific result without loading a conversation.

Markdown is canonical for human records. Locks protect compare-and-replace updates; atomic filesystem replacement prevents partial documents. SQLite transactions protect operational reservations and decisions. Database transactions do not make external process creation atomic; launch intent, process identity, stdin release, and recovery handle that boundary explicitly.

Skills are grouped conceptually into context, engineering, and coordination. Each lives in a standard discoverable folder. References contain substantial conditional procedures; shared CLI documentation avoids duplicated scripts and schema descriptions. Global instructions establish the environment and general behavior rather than loading every process.

Session-start hooks inject the global instructions for ordinary sessions; managed participant prompts include them directly. Setup removes legacy owned blocks from host instruction files and does not install new ones. The plugin remains the source of this context.

## Following a decision across hosts

The [orchestration skill](../skills/orchestrate/SKILL.md) explains how an agent isolates a question, assigns an owner and checks the answer. [Session references](sessions.md) associate relevant host evidence with work. Operators can turn a repeated failure into an [evaluation](evaluations.md) and compare a change to instructions, tools or task boundaries. An evaluator records a judgment against the rubric. The snapshot contains only selected observations and references. Role breakdowns separate execution, owner work and judging. The comparison keeps missing measurements visible. A proposed lesson enters environment memory as a capture. Consolidated knowledge with the same category marker is available to future owners across work scopes. The owner decides whether that experience applies.

Future changes should preserve observable tool contracts or version them intentionally. Add a provider adapter when its CLI can meet the declared process and permission contracts. Add workflow events only when their authority, state transitions, and recovery semantics are defined. Add retrieval complexity when actual memory usage demonstrates a need. Do not add a generic storage or workflow abstraction speculatively.
