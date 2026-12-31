# Synthesize memory

Bound the review by topic, environment or capture set. Compare candidates with existing knowledge. Follow sources where they affect confidence or the decision. Weigh reuse, specificity, scope, evidence and freshness. Neither recency nor confidence alone resolves a conflict.

Combine duplicates, correct obsolete claims when supported and keep unresolved conflicts visible. Exclude secrets, noise, transient progress and unsupported generalizations. Group claims by questions a future agent will search for. Split independent topics when it improves retrieval.

Write focused English records with searchable titles, concise guidance, conditions and sources. For evaluation findings, retain the exact `strategy[CATEGORY]` marker, trial references and reasons to reconsider. Other documents retain their own authority and ownership.

Use `memory put ID --file FILE`, adding `--revision HASH` from `record read` for updates. On conflict, reread and reconcile. Verify the saved record before removing a processed capture with [record delete](../../../docs/records.md#record-operations) and its current revision. Keep the capture if saving fails.

Briefly report meaningful additions, corrections, exclusions and open questions.
