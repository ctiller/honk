# Covering nothing inside spec claims

Proofs §4.6 (`docs/design/04.6-spec-types.md`) says spec code's `+ - *` neither wrap nor raise `Check::overflow`,
and only `/` and `%` carry an obligation (`y != 0`). honki and honkc now judge
evidence before a calc step's `;` that way: `2 * x by { ... }` covers
nothing there. Evidence written inside other spec code is still judged as
if it were executable code, so these are accepted:

* `assert (x * 2 by { ... }) > 0;`
* `ensures (result + 1 by { ... }) > 0;`

The covers-nothing judgment for these (`honki/check/evscope.honk`,
`honkc/tc/tc_evidence_judge.honk`) needs to know each node's spec context
after checking. honki and honkc keep that context only while they
check a node.

No spec question; this records the remaining conformance gap.
