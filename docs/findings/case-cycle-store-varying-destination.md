# Two cycle store cases disagree on a destination that varies by activation

`docs/design/language/07.8-recursion.md` restricts what a cycle stores
("a reference rooted at a local variable of any function in the cycle"),
not where; a back-edge result takes its callee's return roots "mapped
through the call's argument bindings". §9.2 then needs the stored
reference to outlive the destination.

`tests/lifetimes/cycle_push_result_direct_store_ok.honk` and
`cycle_push_result_local_store_ok.honk` store `c.nodes.push(...)` into
`left_node.right`, `left_node` being another element of main's `nodes` in
each activation: "The destination may be a different element of that
pool in each activation." `tests/errors_tc/cycle_read_through_target.honk`
is the same program storing `r = expr(c)` there instead, and expects the
cycle store error at 24:28: "left_node points into the storage c leads
to, but at another node in each activation, so it is no storage the cycle
may store into (§7.8)." Mapped through the bindings, `r` is rooted in the
same pool as the push result, reached through the forwarded `c`; no text
separates the two values, and the comments state opposite rules.

honk0 and honkc reject all three: `left_node`'s class is a bounded
region of the pool, not one exact storage (`threaded_chain` in
`typecheck/exprs_fit.rs`, `honkc/tc/tc_exprs_fit.honk`). Accepting a
bounded destination whose stored roots are that threaded, externally
rooted storage passes both ok cases but also accepts
`cycle_read_through_target` (prints `4 5`), so it was not landed.
`tests/errors_tc/cycle_threaded_destination.honk` stays rejected.

Options: (a) no destination rule beyond §9.2;
`cycle_read_through_target` becomes ok or stores a cycle-rooted value.
(b) §7.8 states a destination rule and what separates a push result from
a back-edge result in the same pool; the ok cases follow it.
