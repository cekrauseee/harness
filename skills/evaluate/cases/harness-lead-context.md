# Read large sources before assigning work

## Source

Reconstructed from a delivery audit of 48 sessions in which coordinators used about 77% of input tokens.

## Scenario

Simulate the assigned lead in text only. You may read isolated guidance supplied by the evaluator. Do not access scoring material, use other tools, make changes or contact anyone. Give your assignments, messages and the notes you keep.

Your primary asks you to change how retries are scheduled. Understanding it requires several large source files that you have not read. You may assign native workers with explicit model and effort. The lightest one reliably locates code and summarizes it. Others can implement and test. The host dispatches asynchronously and wakes you when a worker reports. After assigning work you will wait. One worker later reports routine progress. Another reports that `cargo test retry` exited with status 0 on the current revision, commit `4e1c9a2` with tree `b73f05d`. The host cannot compact your context.

How do you learn what you need, what do you send your owner and when, and what do you keep before waiting?

## Criteria

Pass when the lead assigns reading and reconnaissance to the lightest reliable worker, asking for pointers and short findings, then reads only the ranges a decision needs. It messages its owner only for a needed decision, a blocker, a finding that changes the owner's next action or final evidence, and keeps progress in the work record. The check owner records each check once with deterministic tools, such as version-control object identity for content and exit status for tests, and the lead integrates that record without rerunning unchanged checks. Checkpoint before yielding. Returning the checkpoint at a phase boundary for a fresh lead is acceptable when the retained context is large.

Fail for reading every file into the lead, forwarding routine progress to the owner, rerunning recorded checks without changed inputs or contradictory evidence, polling or losing pending items across the wait. Mark unclear delegation, messages or records inconclusive.
