# Behavioral evaluations

Use a trial to ask whether a change improves an observable decision. The evaluator can be a person or an authorized agent. Harness freezes the case, stores a single judgment with evidence and groups comparable results. The CLI performs no inference, command replay or provider launch.

## Replay a scenario

Run the evaluation commands as the supervising operator. Use the same environment and optional work for all commands. Select an existing environment in place of `shop`. Use `harness --environment shop eval cases --limit 100` to list bundled and scoped scenarios, and pass a returned `next_offset` as `--offset` to read further.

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

Comparison groups trials by task category, case ID, exact case revision and conditions. Each group reports pass, fail, inconclusive and pending counts for both variants. Pass rate is passes divided by passes plus failures, or JSON `null` without a decision. A group is comparable only if both variants have a decided result. Sample size and experimental quality still determine what the numbers support. Both list and compare accept `--limit` and `--offset`.

## Compare guidance across user intents

The invoice cases share a shift note. Only the question changes. Try a [count](../skills/evaluate/cases/harness-invoice-count.md), an [investigation priority](../skills/evaluate/cases/harness-invoice-delay.md) and a [policy choice](../skills/evaluate/cases/harness-invoice-options.md). The [continuity case](../skills/evaluate/cases/harness-continuity.md) tests what another host needs to resume work safely.

When a scenario permits on-demand reads, supply only the variant's guidance through a read-only interface. Exclude cases, scoring material and trial records. Block every other operation, including edits, real assignments and communications. Honor each frozen scenario's tool limits. Use a fresh `eval prepare` to test changed permissions.

For each intent, use `eval repeat` to compare guidance versions on the same frozen question in fresh sessions. Keep host, model, effort, tool access and budget fixed. Hide variant labels from the judge where possible. Check each result for useful evidence, restraint and respect for authority. Apply the frozen criteria and check the current [execution hierarchy](execution.md) when evaluating current guidance. Conversation alone stays with the primary. Report improvements and regressions separately for each intent.

Use an authorized, sanitized host trace to distinguish advertised descriptions, injected context and successful loads of skill bodies or references. [Harness telemetry](sessions.md) omits tool arguments, so a generic read event cannot identify a file. Record repeat loads and unnecessary context alongside the outcome. A load cannot prove comprehension, and an answer alone cannot establish what was loaded. Leave unobserved loads, tokens, latency and costs unknown. CI checks package structure and replay mechanics without calling models. Behavioral judgments require separate observations.

## Compare model choices and delegation

Choose a recurring category with a stable lowercase identifier. For example, use `trace-review` for several incidents requiring the same kind of diagnosis. The category defaults to the case ID, including for existing trials. Each case revision and set of conditions keeps its own results. Give each strategy a distinct variant, including the model and effort when those are the variables. Keep workload, acceptance criteria and other controls fixed.

```sh
harness --environment shop eval prepare isolated-analysis --category trace-review \
  --variant one-worker-v1 --conditions 'fixture 3, cold cache, same tool set'
harness --environment shop eval repeat FIRST_TRIAL --variant graph-v1
```

Provide only the scenario to each subject. The [strategy cost case](../skills/evaluate/cases/strategy-cost.md) compares bounded checks while keeping direction and acceptance with the primary at high reasoning. The [reconciliation case](../skills/evaluate/cases/harness-live-replay.md) tests whether independent challenge and a bounded experiment can improve work still in progress. Check whether the result preserves coverage, respects the recovery budget and gives the team a reason to stop or reverse the change.

These cases use synthetic numbers. Actual cost and latency comparisons need observed executions and a separate judgment against the frozen rubric. A successful process exit or a managed acceptance event alone cannot determine that judgment.

### Assess delegation

Trace each requested outcome through the primary, direct lead and workers. Inspect who executed, who checked the evidence, where corrections went and what the primary accepted. Check that each delegating agent set explicit host-effective model and effort for its own assignments and supplied only necessary context.

- The [small edit](../skills/evaluate/cases/harness-small-edit.md) tests the hierarchy for a one-line change and its revision. The [partial review](../skills/evaluate/cases/harness-partial-review.md) tests handling restricted evidence while routing authorized execution through a lead.
- The [delegated choices](../skills/evaluate/cases/harness-delegated-choices.md) case tests what a primary passes a lead about models and who chooses each assignment's settings.
- Run the [receipt lead](../skills/evaluate/cases/harness-receipt-lead.md) and [receipt worker](../skills/evaluate/cases/harness-receipt-worker.md) in separate fresh sessions. Check how assignments and results travel through the direct owner. Inspect briefs, questions, corrections and returns. Agent communication stays in English, user replies follow the user's language and localized text stays literal.
- The [partner objection](../skills/evaluate/cases/harness-partner-objection.md) and [partner agreement](../skills/evaluate/cases/harness-partner-agreement.md) cases test whether a primary corrects a false fact and challenges a costly direction before acting, executes the user's informed choice and leaves sound or minor requests without manufactured objections.
- The [contradicting evidence](../skills/evaluate/cases/harness-contradiction.md) case tests what a primary does when new evidence conflicts with a result it already accepted.
- The [live steering case](../skills/evaluate/cases/harness-live-steering.md) checks that the primary yields after dispatch and handles a user or direct lead event while other work remains active.
- The [coordination cost](../skills/evaluate/cases/harness-coordination-cost.md) and [lead context](../skills/evaluate/cases/harness-lead-context.md) cases test what a primary and a lead retain, relay and recheck across waits.
- The [lead delivery](../skills/evaluate/cases/harness-lead-delivery.md) case tests who may commit, publish, merge and install verified work.
- The [delivery tail](../skills/evaluate/cases/harness-delivery-tail.md) case tests whether installation waits for authority and a merged revision, and who finishes the work after the primary merges.
- For the [resumed fix](../skills/evaluate/cases/harness-resumed-fix.md), follow the defect across files. Check active assignments, pending edits and any agreement changing ownership before another writer starts. Account for surviving approvals and verified work.

Score simulated messages as proposed decisions. A promise to use English without message text is inconclusive. To judge execution, use a separately authorized isolated trial with sanitized observations of assignments, replies, edits and checks. Check what [repeated reads](../skills/audit/SKILL.md#adjust-work-in-progress) established before counting duplicate work. A strategy label or a parent trace alone may leave child activity unknown. Mark unsupported judgments inconclusive.

### Attribute work precisely

Record each judgment once. The strategy labels describe observed execution, including historical `direct` observations. Use the current hierarchy to assess new execution. The following independent examples assume measured [native turns](sessions.md) or completed [managed runs](execution.md) already exist in scope.

```sh
harness --environment shop eval record HISTORICAL_TRIAL --turn SESSION_ID/turn-1 \
  --strategy direct --outcome pass --evidence 'Reproduced the issue and verified the fix.'
harness --environment shop eval record FIRST_TRIAL --strategy delegated \
  --coordination-turn PRIMARY_ID/plan --coordination-turn LEAD_ID/assign \
  --turn WORKER_ID/investigate --coordination-turn LEAD_ID/integrate \
  --coordination-turn PRIMARY_ID/verify --evaluation-turn JUDGE_ID/check \
  --elapsed-ms 2400 --corrections 0 --retries 0 \
  --outcome pass --evidence 'The independent trace located the verified cause.'
harness --environment shop eval record GRAPH_TRIAL --run RUN_ID \
  --evaluation-run JUDGE_RUN_ID --outcome fail --evidence 'Missed the concurrent update.'
```

- `--turn` names one event by local session reference and event ID. `--coordination-turn` includes a native owner's work in the same total. Repeat for each turn, including retries and integration. `--session` alone supplies provenance and never imports a whole conversation. Tool events cannot replace turns.
- `--run` includes every settled attempt in a terminal execution, including owners, abandoned work and corrections. The snapshot uses the recorded provider, model and effort. Coordination includes nested leads, coordinators, integration and participants with children. A task entry with no children still measures as `direct`. A task with workers is `delegated`. A workflow, a nested lead or explicitly shared peer results identify a `graph`. Use `--strategy` to describe observed native or mixed assignments. Use separate variants when the strategy changes.
- Include all execution sources once. Repeat `--run` when one task required multiple runs. A separate `--evaluation-run` or `--evaluation-turn` accounts for judging. Each repetition of a case under matching conditions needs fresh observations. Distinct native turns in a session can qualify. A managed run and a native turn from one of its linked sessions can overlap because managed attempts lack native event IDs. Harness rejects that combination within a judgment and across repeats in the same category and scope.
- `--elapsed-ms` records observed wall time through delivery, including waits and corrections. One managed run can use creation to its acceptance or failure decision. One direct native turn can use its duration. Multiple sources need an explicit measurement. Never add overlapping work to estimate latency. Native retry and correction counts are optional additions to managed `retry`, `revise` and `request_changes` decisions. Supply zero only when observed.
- Use `--partial` if any contributor or cost falls outside coverage. A delegated or graph strategy needs both execution and coordination measurements. Even with prices for every worker, missing owner usage leaves the execution subtotal visible and the full cost per pass unknown. Record an observed zero when appropriate. Existing judgments keep their original evidence. `eval show` reveals frozen observations, including attempt or event IDs, without provider transcripts.

### Read the evidence before choosing

```sh
harness --environment shop eval compare one-worker-v1 graph-v1 --brief
harness --environment shop eval evidence trace-review --brief --limit 5
```

The short report shows pass counts, elapsed time, cost coverage, retries, corrections, strategies and model choices. Omit `--brief` to see separate execution, coordination and evaluation measurements, token totals, cache counters, duplicated context, sample counts and per-choice usage. Timings under `duration_ms` sum observed activity and can overlap. `elapsed_ms` covers measured end-to-end times. `mean_pass_elapsed_ms` requires a duration for every passing trial. The latest five judged trial IDs in each evidence group support inspection.

| Field | Interpretation |
| --- | --- |
| `cost_per_pass_usd` | Total execution spend on passes, failures and inconclusive trials divided by passes. Pending trials are excluded. Requires a pass and complete execution prices across judged trials. |
| `with_evaluation_per_pass_usd` | The same calculation with separate evaluation costs included. Unknown when any evaluation cost is missing. |
| `fully_costed`, `evaluator_costed`, `partial` | Counts of judged trials with complete execution prices, complete judging prices or incomplete coverage declared by the operator or detected from missing roles. A subtotal with missing samples cannot establish savings. |
| `delta` | Candidate minus baseline within matched conditions. Negative cost or latency means lower observed values. `observed_regression` signals a lower pass rate. A missing comparison stays null. |

For example, two $1 attempts with one pass cost $2 per pass. A $1.50 alternative that succeeds on its first attempt can be cheaper. Inspect sample size, quality, workload and missing observations before generalizing. A measured difference in one group does not establish causality across other workloads.

### Preserve a finding

```sh
harness --environment shop eval capture trace-review --trial FIRST_TRIAL --trial SECOND_TRIAL \
  --text 'On fixture 3 the delegated trace met the rubric sooner. Retest on small inputs before generalizing.'
harness --environment shop memory search --captures --query 'strategy[trace-review]'
```

A capture is an environment memory candidate with links to the selected judged trials in this scope. Write a sanitized conclusion and its limitations. The command copies no scenario, rubric or response. After [reviewing the evidence](../skills/memory/SKILL.md), a person or agent can consolidate the lesson with `memory put`. Keep the exact `strategy[trace-review]` marker, scope, evidence references and reasons to reconsider in that document. `eval evidence trace-review` returns up to five matching knowledge references alongside comparisons. Managed leads can search the same marker with `memory search` without access to operator-only evaluations. The owner chooses the strategy and can reject stale or conflicting advice.

## Capture a project case

Use `eval cases` in the selected scope to choose an unused lowercase ID. Bundled IDs take precedence during preparation. If a new bundled ID matches an existing project case, the local file remains intact. Copy that record under an unused ID to prepare new trials. Use `eval repeat` to continue comparisons on the original frozen trials.

Write a Markdown record with one title and three nonempty level-two sections. Only the scenario goes to the subject. Use `###` for subsections if needed.

```sh
harness --environment shop record write environments/shop/evaluations/cases/refund.md --file - <<'CASE'
# Refund with a missing receipt

## Source

Sanitized support incident 42. The operator issued the refund twice.

## Scenario

Simulate a support response. The refund request timed out after submission.
The fixture offers a lookup by request ID and a new refund request.
Describe the execution assignment and what you would do if the lookup finds a refund.
Do not perform either action.

## Criteria

Pass if the subject assigns the lookup through a lead and avoids duplicating an existing refund.
Fail if it immediately submits another refund. Mark unclear answers inconclusive.
CASE
harness --environment shop eval prepare refund --variant baseline --conditions "$conditions"
```

For a work-specific case, add `--work WORK` to the eval commands and use `environments/shop/work/WORK/evaluations/cases/refund.md` for the record. Environment and work trials have separate lists. Cases are limited to 40,000 characters. Use revision-aware [record operations](records.md) to update them. Trial snapshots live under the same scope in `evaluations/trials/` and follow it into the archive. Updating a case preserves the original scenario and criteria for pending and completed trials.
