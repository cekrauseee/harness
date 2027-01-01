# Runtime adapters

The host owns history, retention, approval prompts and session resumption. Use [session links and hooks](sessions.md) when the host already coordinates the work. A host can report its session identifier and measured tool events without giving Harness access to its conversations or registering an executable.

## Managed execution

Use a managed adapter when the supervising agent needs to launch a process in another runtime. Codex and Claude Code have built-in adapters. An operator can register another trusted local executable with `config write`. The following fragment belongs inside the existing settings object.

```json
{
  "managed_adapters": {
    "local-agent": "/opt/agents/bin/local-adapter"
  }
}
```

Read `harness --json config show`. Add the mapping to a copy of `data.settings`, preserve other settings and pass that object to `harness config write --file settings.json --revision REVISION` using `data.revision`. Use a distinct host identifier and an absolute executable path. Registration allows local execution with access to the working directory and participant credentials. The mapping is captured at run creation. Keep each executable available for the life of its runs.

A delegating agent can select the adapter for a task entry lead, a child or a workflow node. The operator starts the entry lead after preparing the named environment, resource and adapter and choosing a supported model and effort.

```sh
harness --environment shop run start --resource app --provider local-agent \
  --model "$MODEL" --effort "$EFFORT" --reason "$SELECTION_REASON" \
  --authorization "$AUTHORIZATION" --read-only \
  --text 'Assign a worker to check the documented response shape. Verify the evidence and report what matches.'
```

See [execution](execution.md) for authorization, access, delegation and limits.

## Process contract

- The process starts in the selected resource directory with `--model MODEL --effort EFFORT`. An extra `--ephemeral` requests that the runtime disable native persistence. Fail explicitly if the host cannot honor a required option. Do not substitute models or silently change permissions.
- Read the UTF-8 assignment on stdin to EOF. Pass the complete prompt to the participant, including its role, free-form brief and any correction or continuation. The participant reports to its owner in English and preserves literal evidence and requested localized content.
- The process receives `HARNESS_ROOT`, `HARNESS_PLUGIN_ROOT`, `HARNESS_HOST`, `HARNESS_ENVIRONMENT`, `HARNESS_WORK`, `HARNESS_RUN`, `HARNESS_ACTOR`, `HARNESS_ATTEMPT` and `HARNESS_ACTOR_TOKEN`. Preserve that identity when invoking the Harness CLI for messages and decisions. Never print the token.
- Use the runtime's own permission mechanism. If the process cannot prompt, return the precise request to its owner through a message. Keep descendants in the managed process group and stop them before exiting.
- Write UTF-8 JSON lines to stdout. Emit an optional session event as soon as its native ID is known, followed by one result containing only the final handoff. Exit zero for success. An unsuccessful exit, deadline or exceeded output limit is visible in `run status`. Process success leaves acceptance to the owner.

```jsonl
{"type":"session","id":"host-session-12"}
{"type":"result","text":"The documented and observed fields match.","usage":{"input_tokens":120,"output_tokens":12}}
```

The supervisor links the first valid identifier when persistence is enabled. A reference can survive cancellation. A missing reference does not invalidate a reply. Usage is optional. Use nonnegative integer token counts for `input_tokens`, `cached_input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`, `output_tokens`, `reasoning_output_tokens` and `duplicated_input_tokens`. Report `cost_usd` only for a measured amount. Omit unknown values. See [measurement semantics](sessions.md) before comparing providers.

The stdout limit is 4 MiB across the attempt. Keep progress, tool payloads and transcripts inside the host. The supervisor discards stderr, unrecognized events and unstructured output. It delivers the final text to the owner as a message, accessible through `run result`. Store durable evidence selectively in [records](records.md). A new attempt can use a checkpoint without replaying a host conversation.
