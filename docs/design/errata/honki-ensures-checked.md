# honki checks an ensures without runtime_check

Proofs §4.1 and language §9.3 check an `ensures` at run time only under
`runtime_check()`, but honki performs `Check::contract` (exit 70,
"contract failed") on a false bare `ensures` and on one `by { sorry(..) }`.
Fix: honki records it as a false obligation, and stops at it per targets
§5.2, without performing the Check.
