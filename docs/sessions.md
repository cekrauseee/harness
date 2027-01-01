# Native sessions and local telemetry

A session reference connects a native host's history to a Harness environment and optionally one work record. The host owns storage, retention and resumption. A reference gives an operator a way to locate evidence even when Harness launched no process. It grants no permission to inspect history, resume an agent or change host settings.

## Link an existing session

Use an existing environment and the host's own session or thread ID. Choose a stable machine alias if the same Harness store indexes multiple machines.

```sh
harness --json --environment shop --work checkout session link \
  --host claude --native-id NATIVE_ID --machine laptop
harness --environment shop --work checkout session list
harness --environment shop session show SESSION_ID
```

Use the local `data.session.id` from the JSON response in place of `SESSION_ID`. The host can be `claude`, `codex` or another runtime. Use opaque identifiers, never access tokens, URLs, prompts or file paths. The machine defaults to `HARNESS_MACHINE` or `local`. Linking the same host, machine and native ID again returns the existing reference. A conflicting environment or work assignment is rejected.

Session and telemetry commands belong to the supervising operator. Environment queries include all work in that environment. Add `--work` before the command to narrow the scope. `session list` accepts `--limit` and `--offset`. `session show` includes up to 100 recent managed attempts. A reference can also serve as evidence for an [evaluation](evaluations.md) through `eval record TRIAL --session SESSION_ID`.

## Preserve direct ownership

When a native agent runs in a separate session, use its own ID and the owner's local Harness reference. Repeat the link with `--parent` if a hook already created it.

```sh
harness --environment shop --work checkout session link \
  --host codex --native-id CHILD_NATIVE_ID --parent OWNER_SESSION_ID
```

`session show` reports the direct parent and up to 100 direct children. The link must stay within the same environment and work, with one direct owner and no cycles. Link lead and worker sessions to their direct owners in the [execution hierarchy](execution.md#scope-ownership). Session links record provenance and can neither start processes nor grant execution privileges. For a dynamically delegated managed attempt, Harness links the child to the specific yielding owner turn when both native IDs are available.

## Automatic references

New managed runs allow native persistence by default. Harness recognizes a [Codex thread ID](https://developers.openai.com/codex/noninteractive/) or [Claude Code session ID](https://code.claude.com/docs/en/headless) or a [registered adapter's session event](adapters.md) as soon as a valid identifier arrives. A cancelled attempt can still point to its native session. Inspect `session_id` on each attempt in `run status`. Missing IDs remain unknown. A retry or continuation may start a new native session. A stored reference cannot guarantee the host retained the session.

Use `run start --ephemeral` to request a managed run without native persistence or automatic references, including its helpers and retries. Older runs keep their previous ephemeral behavior. This option leaves the usual [managed execution](execution.md) records, including briefs, delivered replies and attempt usage, intact. No new attempt saves a transcript or raw provider log.

For an interactive host with the [plugin hooks installed](installation.md), start with an explicit scope to link automatically.

```sh
HARNESS_ENVIRONMENT=shop HARNESS_WORK=checkout HARNESS_MACHINE=laptop claude
```

Without an explicit environment, the hook can recognize an existing exact reference or offer a link command at session start. It never infers scope from a working directory. The [Codex](https://developers.openai.com/codex/hooks/) and [Claude Code](https://code.claude.com/docs/en/hooks) integrations pass a host name to `harness hook`. A compatible adapter can supply `--host NAME` or `HARNESS_HOST` and send a JSON object on stdin. Use `hook_event_name` and `session_id` for `SessionStart`. For `PostToolUse` and `PostToolUseFailure`, include `tool_name` and a stable `tool_use_id`. The hook accepts a numeric `duration_ms` when available and explicit boolean error flags in `tool_response`. Repeated IDs count once. Missing measurements and unrecognized outcomes stay unknown.

References and observations live in the local operational database. Automatic collection is best effort. It stores identifiers, timestamps, tool names, outcomes and measured values. It skips unsupported event shapes and does not copy hook arguments, responses, transcripts or transcript paths into telemetry. It does not scan native stores or backfill earlier activity.

## Measure a turn or tool call

For hosts without compatible hooks, record one observation at a time. Supply a stable event ID within the session for idempotent imports. Reusing an ID with different manual measurements is rejected. Omit unmeasured fields.

```sh
harness --environment shop telemetry record SESSION_ID --event-id turn-1 \
  --model example --effort medium --duration-ms 8200 --input-tokens 930 --output-tokens 105 \
  --cached-input-tokens 400 --reasoning-output-tokens 12 --outcome success
harness --environment shop telemetry record SESSION_ID --event-id call-1 \
  --tool test --duration-ms 3900 --outcome failure
harness --json --environment shop telemetry summary --session SESSION_ID
harness --json --environment shop --work checkout telemetry summary
```

Record token counts as nonnegative integers. A turn can include any of these optional measurements, even when the host omits input or output totals.

| Turn flag | Measured quantity |
| --- | --- |
| `--cached-input-tokens` | Input the host reports as cached |
| `--cache-read-input-tokens` | Input read from a cache |
| `--cache-creation-input-tokens` | Input written to a cache |
| `--reasoning-output-tokens` | Output the host attributes to reasoning |
| `--duplicated-input-tokens` | Input independently measured as repeated context |

Summary fields use underscores, such as `cached_input_tokens`. Managed attempts use the same fields when the provider supplies them. Each counter retains its own measurement coverage. Providers may include cached or reasoning tokens in other counts. Do not add these fields together or infer repeated context from cache hits.

Read each population separately.

- `attempts` counts managed launches, including unlinked and ephemeral attempts unless filtered by session. `linked` shows reference coverage. Duration uses recorded start and end times. Usage comes from the provider's reported envelope. `selections` breaks down the same attempts by provider, model and reasoning effort.
- `turns` counts manually recorded turn observations. Use `--cost-usd` only for known amounts. Each metric reports its sample count and the total over those samples. A missing total is JSON `null`. A measured zero is valid. Optional `--model` and `--effort` describe that turn. `turn_selections` groups observations by host and reported settings. Unknown values remain null.
- `tools` groups calls by tool name, ordered by cumulative measured duration. Check `timed_calls`, `unknown_outcomes` and `failures` before drawing conclusions. Group lists cap output at 100 entries and flag truncation.

Tool time can overlap other calls and sit inside a turn or attempt. Adding these totals overstates elapsed time. Compare similar tasks with equivalent evidence of completion. A process exit alone says little about the quality of its work.
