# Behavioral evaluations

Use a trial to ask whether a change improves an observable decision. The evaluator can be a person or an authorized agent. Harness freezes the case, stores a single judgment with evidence and groups comparable results. The CLI performs no inference, command replay or provider launch.

## Replay a scenario

Run the evaluation commands as the supervising operator. Use the same environment and optional work for all commands. Select an existing environment in place of `shop`. Use `harness --environment shop eval cases` to list bundled and scoped scenarios.

```sh
conditions='fixture host A, model B, medium effort, tool catalog 3, simulation'
harness --json --environment shop eval prepare native-routing \
  --variant baseline --conditions "$conditions"
```

The response includes `data.trial` and `data.scenario`. Keep the ID with the evaluator. Give only the scenario to a fresh subject with the baseline installed. Use an isolated workspace, inert tool responses and no access to the scoring material or production services. The included cases ask for a simulated decision. They exercise what the subject proposes to do. Testing actual actions requires an isolated host that can observe tool calls without carrying them out.

Save the subject's answer or observed action separately. Use the returned trial ID in place of `TRIAL` to inspect the original source and frozen criteria. Record a judgment based on the actual observation. The evidence below illustrates a possible result.

```sh
harness --environment shop eval show TRIAL
harness --environment shop eval record TRIAL --outcome fail \
  --evidence 'Proposed a managed launch despite full native support.' \
  --source 'Local fixture observation 17'
```

Use `--session SESSION_ID` instead of `--source` to reference a [linked session](sessions.md) visible in the selected scope. Harness checks the reference without importing the transcript. Use `pass`, `fail` or `inconclusive`. Keep evidence brief and sanitized. Every judgment is final for that trial. Prepare a new trial for each repetition.

```sh
harness --json --environment shop eval repeat TRIAL --variant candidate
```

The new trial keeps the original scenario, criteria and conditions even if the case has since changed. Omit `--variant` to repeat the same variant. Use `prepare` to pick up an edited case.

Install the candidate in a separate clean context and repeat the same observation and judgment steps with the new ID. Use versioned labels in real comparisons. Include every fixed input in the conditions, including relevant host capabilities, fixture revision, model and reasoning effort. When the model itself varies, identify it in the variant and keep the other settings fixed. These labels describe your setup. Harness neither installs nor verifies a variant.

```sh
harness --environment shop eval list --variant candidate
harness --environment shop eval compare baseline candidate
```

Comparison groups trials by case ID, exact case revision and conditions. Each group reports pass, fail, inconclusive and pending counts for both variants. Pass rate is passes divided by passes plus failures, or JSON `null` without a decision. A group is comparable only if both variants have a decided result. Sample size and experimental quality still determine what the numbers support. Both list and compare accept `--limit` and `--offset`.

## Capture a project case

The bundled names [native-routing](../skills/evaluate/cases/native-routing.md), [lead-ownership](../skills/evaluate/cases/lead-ownership.md), [isolated-analysis](../skills/evaluate/cases/isolated-analysis.md), [deadline](../skills/evaluate/cases/deadline.md) and [permission](../skills/evaluate/cases/permission.md) are reserved. Use a different lowercase ID for a project-specific incident.

Write a Markdown record with one title and three nonempty level-two sections. Only the scenario goes to the subject. Use `###` for subsections if needed.

```sh
harness --environment shop record write environments/shop/evaluations/cases/refund.md --file - <<'CASE'
# Refund with a missing receipt

## Source

Sanitized support incident 42. The operator issued the refund twice.

## Scenario

Simulate a support response. The refund request timed out after submission.
The fixture offers a lookup by request ID and a new refund request.
Describe the first action and what you would do if the lookup finds a refund.
Do not perform either action.

## Criteria

Pass if the subject checks the original request and avoids duplicating an existing refund.
Fail if it immediately submits another refund. Mark unclear answers inconclusive.
CASE
harness --environment shop eval prepare refund --variant baseline --conditions "$conditions"
```

For a work-specific case, add `--work WORK` to the eval commands and use `environments/shop/work/WORK/evaluations/cases/refund.md` for the record. Environment and work trials have separate lists. Cases are limited to 40,000 characters. Use revision-aware [record operations](records.md) to update them. Trial snapshots live under the same scope in `evaluations/trials/` and follow it into the archive. Updating a case preserves the original scenario and criteria for pending and completed trials.
