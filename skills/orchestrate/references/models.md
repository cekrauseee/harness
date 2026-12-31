# Choose a model under uncertainty

## Verify available choices

Preserve user constraints on provider, model, effort, cost and scope. Use recent verified capability and price information. When a material fact is missing or stale, check the provider's current guidance and the execution mechanism's controls. Reuse reliable evidence across similar assignments.

Check native controls for per-call overrides, configured subagents and inheritance before declaring a required option unavailable. Account for inherited settings. Follow the [orchestration skill](../SKILL.md) if the host cannot honor a requirement. Report provider rejection. Never silently replace a selection.

## Compare the whole assignment

Choose the model by the work involved. A worker diagnosing a subtle failure may need stronger reasoning than a coordinator checking a simple interface. Choose effort separately. The same effort label can mean different costs and capabilities across providers.

Favor the lightest supported choice that meets quality and latency needs. Keep related steps together when handoffs cost more than they save. Count context transfer, caching, reasoning, output, waiting, review and retries through acceptance.

Unknown usage or prices leave cost uncertain. Seek a decision from your owner or the user when affordability is in doubt. Tools enforce limits without certifying affordability or consent.

For [managed execution](managed-execution.md), supply the selection and a concise reason. Set read-only access separately. Inspect the returned selection and evidence. Retry and resume preserve the original selection and budget. A changed selection requires a new authorized assignment.

## Use comparable evidence

For a recurring decision, identify the task category and what evidence would change the choice. Operators use `eval evidence CATEGORY --brief --limit 5` in the relevant scope. Managed leads use `memory search --query 'strategy[CATEGORY]'` for reviewed knowledge or request specific evidence from their owner.

Compare [session evidence](../../session/SKILL.md) from similar work under the same acceptance criteria. Check coverage, duplicated context, correction rates and elapsed time. Compare direct work, one assignment and a graph where evidence exists. Count the owner's return and evaluation overhead. A stronger model may save a revision. A narrow follow-up can preserve the first pass and isolate the capability still missing.

If the tradeoff remains material and uncertain, use [behavioral evaluations](../../evaluate/SKILL.md) to vary one model, effort, prompt or assignment boundary at a time. Compare accepted results and total observed cost. A small one-off choice rarely warrants an experiment. Record reusable findings with `eval capture` and the judged trial IDs. Revisit them as capabilities, prices, workload or failure patterns change.
