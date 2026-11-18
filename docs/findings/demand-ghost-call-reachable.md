# Whether a demand used only in ghost code is reachable is unstated

`docs/design/04.4-demands-and-evidence.md` §4.4: `build` and `run` require
every reachable `fn` and `struct` demand implemented;
`docs/design/04-proofs-and-lean-kernel.md` §4.1 erases ghost code before
emission, while honki runs it (`docs/design/05-reference-semantics.md`).

Evidence: `honki/check/demands.honk` (`demand_called`) and
`honki/check/literals.honk` report "does not define this yet" for a call
of an unimplemented `fn` demand, or a literal of an uncompleted open
struct, in spec code (a `by` block, contract, claim, loop invariant or
`where` predicate) of `program main`, as in
`let k = 1 by { assert f(1) == f(1); };`; in its executable code they are
errors.

Options: (a) a use in a `by` block, contract or claim is reachable, an
error as in executable code; (b) only executable code's uses are, since
ghost code is erased; (c) ghost code may use an unimplemented demand only
as an uninterpreted function.
