# "a long-distance return may only carry references to globals or static data" is no spec rule

`tests/errors_tc/exception_borrow_escape.honk` (and
`tests/errors_tc/from_holder_escape.honk`) expect this message, which is
`honki/check/extent.honk`'s (`carries_static`). §7.9
(`docs/design/language/07.9-return-from.md`) checks `E` "against `R` as a
returned value is", and §9.1 forbids a reference outliving its target's
owner: a carried view rooted in a frame the return leaves is an error,
one rooted in the target's caller is not.
`tests/coverage/tcc_return_from_block_param_refs.honk` (ok) returns
references to `outer`'s parameters through a block; `honki` accepts it,
requiring of each call on the way to `outer` that a carried reference
parameter name storage of `outer`'s caller.

`exception_borrow_escape` throws `scratch[..]`, a view of `fail`'s local,
through `stdlib/exception.honk`'s generic `handler`. `honki check` exits 0
on it, and on `return [scratch[..]] from handler` written in `fail`
itself: `honki/check/stmt.honk` sends a return to a generic target to
`check_generic_from`, which never reaches `carries_static`.

Fix: word both cases' message by the outlives rule (a reference carried
by a long-distance return outlives the variable owning its target);
`honki` then judges the carried view's root against the frames left,
for generic targets too.
