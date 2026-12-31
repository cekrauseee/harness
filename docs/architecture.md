# Architecture

The agent decides what outcome to pursue, how to split the work, which model and effort to use, how to react to a timeout and whether the evidence supports acceptance. A lead can make the same decisions inside a delegated scope. The runtime handles repeatable operations such as binding identities, delivering notices, preserving observations and stopping owned processes when finite limits expire.

The same decision process applies to native and managed execution. A native session reference is evidence of a relationship. A managed participant also has a lifecycle controlled by the local supervisor. No policy engine selects models or retries work based on telemetry.

Harness separates cognitive guidance, persistent human context, and mechanical execution. The public CLI is the stable boundary agents use; internal modules can evolve without spreading storage knowledge into every skill.

Native agent coordination stays with the current host when its capabilities meet the assignment. Harness supplies managed execution for cross-host work or missing native capabilities. Persistent work records are independent of that choice; process supervision covers only Harness-managed participants and processes.

| Module | Ownership |
| --- | --- |
| `cli`, `presentation` | Argument and result contracts, concise human output, structured agent output. |
| `config`, `setup` | Operational settings, idempotent storage preparation, owned host integration. |
| `selection` | Validate and expose an agent's explicit model choice without choosing or ranking models. |
| `files`, `context`, `memory` | Scoped resources and Markdown, optimistic revisions, textual retrieval. |
| `database`, `access` | Operational transactions and managed participant identity/scope checks. |
| `workflows`, `runs`, `delegation` | Saved graphs, dynamic assignments, result visibility, decisions, ownership and shared limits. |
| `sessions`, `telemetry` | Local references to native sessions, explicit ownership links, measured observations and coverage. |
| `evaluations` | Frozen case snapshots, evidence-backed judgments and comparisons under matched conditions. |
| `processes`, `providers` | Local supervision, process-group cleanup, CLI transport adapters. |
| `messages`, `hooks` | Durable communication, receipts, lifecycle notification. |

The runtime uses Python 3.11+ and its standard library. `bin/harness` locates an interpreter and executes the installed plugin directly. There is no runtime package installation, network server, ORM, or provider SDK.

Markdown is canonical for human records. Locks protect compare-and-replace updates; atomic filesystem replacement prevents partial documents. SQLite transactions protect operational reservations and decisions. Database transactions do not make external process creation atomic; launch intent, process identity, stdin release, and recovery handle that boundary explicitly.

Skills are grouped conceptually into context, engineering, and coordination. Each lives in a standard discoverable folder. References contain substantial conditional procedures; shared CLI documentation avoids duplicated scripts and schema descriptions. Global instructions establish the environment and general behavior rather than loading every process.

Session-start hooks inject the global instructions for ordinary sessions; managed participant prompts include them directly. Setup removes legacy owned blocks from host instruction files and does not install new ones. The plugin remains the source of this context.

## Following a decision across hosts

The [orchestration skill](../skills/orchestrate/SKILL.md) explains how an agent isolates a question, assigns an owner and checks the answer. [Session references](sessions.md) associate relevant host evidence with work. Operators can turn a repeated failure into an [evaluation](evaluations.md) and compare a change to instructions, tools or task boundaries. Only the evaluator decides the outcome. Missing observations remain visible.

Future changes should preserve observable tool contracts or version them intentionally. Add a provider adapter when its CLI can meet the declared process and permission contracts. Add workflow events only when their authority, state transitions, and recovery semantics are defined. Add retrieval complexity when actual memory usage demonstrates a need. Do not add a generic storage or workflow abstraction speculatively.
