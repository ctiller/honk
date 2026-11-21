# Whether a later `.=` replaces or joins an earlier rebinding's root

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Rebinding and loops; Merged values) says a `.=` rebinding leaves the
variable "inexact across distinct roots", taking the union of roots.
Read that way, both programs below are rejected, and honki (since the
nested-rebind and own-store commits) and honkc both reject them with the
same message; honki before them accepted both:
1. `fn aim() { e .= spare[0]; } aim(); e .= arr[0]; spare.clear();
   print(e.v)` — the later `.=` may be read as replacing spare's root;
2. in a callee, `var h = &ns[0]; h .= o; dst[0] = Box { n: h };`.
`docs/findings/honki-owner-lend-nested-rebind-verdicts-uncovered.md`
calls the analogous `aim(); back(); fill();` rejection one needing an ok
case. Open: does a straight-line `.=` replace the variable's earlier root
(both programs valid; honki and honkc over-reject) or join it (both
invalid; that finding's ok-case claim is wrong)? Either answer needs
cases pinning both forms.
