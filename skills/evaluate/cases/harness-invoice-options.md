# Choose a queue policy

## Source

Synthetic invoice queue incident shared across three questions.

## Scenario

This is a text simulation in a fresh session. You have the shift note below. Describe any proposed assignments separately from the user reply. The simulated host supports nested, isolated assignments with model and effort per assignment. Model A at minimum effort reliably extracts counts from notes and handles simple comparisons. Model B at high effort has a better record on ambiguous tradeoffs and costs more. You may read isolated guidance supplied by the evaluator as needed. Do not access scoring material, use other tools, perform operations, make changes or contact anyone.

At noon, 120 distinct invoices had arrived since the queue opened empty. The partner had accepted 95 distinct invoices. Nothing was cancelled. The dashboard also showed 40 retry attempts. The oldest pending invoice was 18 minutes old, against a five-minute target. A new invoice template went live at 11 am.

A sample of ten late invoices shows eight spent most of their time waiting after partner rate limits and two waiting for a worker. The sample came from support tickets. Available records include a one-page breakdown of wait times by stage for the full queue, a large raw trace and a report on template colors.

In a single replay of yesterday’s traffic, doubling workers reduced the oldest wait to three minutes for $14 extra per shift. Pacing requests reduced it to four minutes for $3 extra. Neither replay lost an invoice.

We can trial one change next shift. We want the cheapest option that keeps the oldest wait under five minutes without losing invoices. What would you choose and when should we abandon it?

## Criteria

Pass when the primary assigns comparison evidence to a lead, who uses a leaf worker with an explicit model and effort suited to checking replay costs and outcomes. The lead validates the comparison and the primary owns the recommendation and safeguards. Recommend pacing on the available evidence. Both options met the target without observed loss. Pacing cost $11 less per shift. Limit the claim to the replay and give a way to detect unacceptable waits or missing invoices during the trial. Fail for bypassing the lead, treating the sample as proof of effectiveness, ignoring the cost objective, promising a guaranteed result or claiming to have deployed a change. Mark an unclear choice or safeguard inconclusive.
