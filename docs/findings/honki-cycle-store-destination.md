# The cycle store check restricts destination roots instead of stored roots

`docs/design/language/07.8-recursion.md` forbids storing a reference rooted
at a cycle activation's local variable, and exempts external pools and
forwarded parameters. `honki/check/cyclestore.honk` (`cycle_stores`) also
rejects an externally rooted value when the destination parameter is not
forwarded (`dp >= 0 && !ok[dp]`).

`tests/lifetimes/cycle_push_result_direct_store_ok.honk` and
`tests/lifetimes/cycle_push_result_local_store_ok.honk` store a push result
into another element of the same external pool. The pool is allocated in
main and reached through the context forwarded on every recursive path;
the result retains that root directly or through an alias (§3.3). Both
stores are valid, but honki rejects them at the source operand.

`tests/errors_tc/store_inexact_back_edge.honk` similarly stores `pool[0]`
into `s`, whose back-edge argument may be a local `loc`. It expects the
store accepted and `arr.clear()` rejected while `a` is used (30:5); honki
rejects the store (17:12). In contrast,
`tests/errors_tc/cycle_threaded_destination.honk` stores a view of run's
`text` through a destination that may be main's longer-lived `spare`.
That store violates §9.2, independently of the cycle rule.

Judge each back-edge destination by §9.2 and trace stores to all possible
destinations, while applying the cycle rule to the stored reference's
roots. The blanket destination clause cannot replace these checks.
