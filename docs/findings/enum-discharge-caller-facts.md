# Caller facts and an uncontracted enum discharge

`tests/coverage/syn_discharge_requires_ok.honk` expects `finish(x: Lease.Held)`
to read `x.value` and drop `x` successfully. Its caller constructs
`returned: true`, but `finish` neither requires nor establishes `x.returned`.

`docs/design/language/09.8-linear-resources.md` requires an owned resource's
discharge predicate at its exit. `docs/design/04.2-proof-automation.md` gives
the function's contracts as proof hypotheses. The documents do not state that
a caller's actual field values become hypotheses in an uncontracted body.
Exempting enum parameters from discharge also accepts the false-value caller.

The 2026-11-26 full C run rejects this case at 15:11, the parameter's drop.
`honkc/proof/testdata/enum_discharge/` contains paired uncontracted, explicitly
required, and settling-body cases to distinguish these behaviors.

Under modular checking, the positive case needs `requires x.returned` or a body
that establishes the predicate. Alternatively, the language would need defined
inferred value preconditions and their enforcement at every call. Keep this
expectation conflict open pending contract review; neither the acceptance case
nor the specification is changed by this finding.
