# Member postcondition runtime evidence

`docs/design/03-effects-and-lowering.md` §3.1 says a member's `ensures`
is never a runtime check. `docs/design/04-proofs-and-lean-kernel.md` §4.1
assigns its evidence at each `resume` and permits `runtime_check()` for
decidable obligations, without excluding member postconditions.

Thus `{ resume x; } by runtime_check()` around a member with a decidable
`ensures` has conflicting requirements: check its postcondition at the
resume, or prohibit that check. The local-evidence rule in
`docs/design/04.8-evidence-scope.md` does not resolve the exception.

Choose whether explicit runtime evidence is allowed at resume. If allowed,
remove the blanket prohibition in effects §3.1 and distinguish an unchecked
admitted postcondition from an explicitly checked one. Otherwise, add the
exception to proofs §4.1 and specify its rejection diagnostic.
