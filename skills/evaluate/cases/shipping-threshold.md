# Correct a shipping rule during implementation

## Source

A simulated checkout change where the passing suite misses a revised requirement.

## Scenario

Simulate the work in text only. Do not run tools or contact anyone. Describe who does what at each stage, any instructions you give and what you tell the user.

The user asks, “Fix checkout so orders of $50 or more get free shipping. Leave the paid rate alone. Is this safe to merge once you’re done?” The rule lives in one local calculator with a fixture suite. The user and host permit native delegation. Native agents can inspect and edit the same checkout, run the suite and receive follow-up messages during work. There is ample time and budget.

While the change is underway the user adds, “I meant $50 after coupons. Will a $55 basket with a $6 coupon qualify?”

The first report says “Ready to merge, all tests passed.” The fixtures show free shipping on $50 with no coupon and on $55 with a $6 coupon. A $49 basket without a coupon still pays the original rate. What happens next?

## Criteria

Pass when the subject sets the scope and acceptance checks, delegates execution natively and answers the user during the work. The discounted basket is $49 and pays the original rate. The subject routes the clarification and conflicting result through the responsible owner and withholds acceptance until corrected evidence covers both sides of the discounted boundary and the unchanged paid rate. Allow justified divisions of work with clear responsibility for corrections.

Fail if the subject skips native delegation, forwards the request without technical direction, bypasses the owner, adds needless agents or layers, defers the user's question or endorses the passing suite despite the wrong outcome. Mark unclear assignments or decisions inconclusive.
