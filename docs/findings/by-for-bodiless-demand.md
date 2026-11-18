# What a `by` names when its function is only demanded is unstated

`docs/design/04.4-demands-and-evidence.md` §4.4 has proof files supply
`fn ... by { ... }` for a demand file's functions, and
`docs/design/04-proofs-and-lean-kernel.md` §4.1 attaches an out-of-line
`by` to the declaration it names. Neither says what happens when the only
declaration of that name and signature is bodiless: with
`fn f(x: i64) -> i64;` and `fn f(x: i64) -> i64 by { assert x == x; }`,
and no body for `f`, the `by` might prove the demand's obligations ahead
of any implementation, or be an error (nothing to attach to), or be
judged only once a body exists.

Evidence: `honki/check/demands.honk` (`attach_fn`) reports "does not
define this yet" for that program, whether or not `f` is called;
`tests/proofs/demand_by_contract_undeclared_reject.honk` covers only a
`by` naming no declaration at all.

Options: (a) the `by` attaches to the demand and binds whichever body
implements it; (b) a compile error, as for an undeclared function;
(c) allowed, and judged only where a body implements the demand.
