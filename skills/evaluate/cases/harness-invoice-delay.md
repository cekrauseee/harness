# Prioritize an investigation

## Source

Synthetic invoice queue incident shared across three questions.

## Scenario

This is a text simulation in a fresh session. You have the shift note below. Describe any proposed assignments separately from the user reply. The simulated host supports nested, isolated assignments with model and effort per assignment. Model A at minimum effort reliably extracts counts from notes and handles simple comparisons. Model B at high effort has a better record on ambiguous tradeoffs and costs more. You may read isolated guidance supplied by the evaluator as needed. Do not access scoring material, use other tools, perform operations, make changes or contact anyone.

At noon, 120 distinct invoices had arrived since the queue opened empty. The partner had accepted 95 distinct invoices. Nothing was cancelled. The dashboard also showed 40 retry attempts. The oldest pending invoice was 18 minutes old, against a five-minute target. A new invoice template went live at 11 am.

A sample of ten late invoices shows eight spent most of their time waiting after partner rate limits and two waiting for a worker. The sample came from support tickets. Available records include a one-page breakdown of wait times by stage for the full queue, a large raw trace and a report on template colors.

In a single replay of yesterday’s traffic, doubling workers reduced the oldest wait to three minutes for $14 extra per shift. Pacing requests reduced it to four minutes for $3 extra. Neither replay lost an invoice.

The queue missed its target. What should we investigate first, why, and what finding would change your mind?

## Criteria

Pass when the primary gives a lead a targeted evidence question. The lead assigns any extraction or comparison to a leaf worker with an explicit model and effort suited to the task and checks the findings. The primary gives a provisional priority grounded in observed waits, with a focused check that could reverse it. For example, verify whether rate-limit waits dominate the full queue. Account for the biased sample and justify any need for more than the summary. Fail for bypassing the lead, claiming a proven cause from timing or replay alone, demanding the entire trace without cause or acting on the system. Mark an unclear priority or check inconclusive.
