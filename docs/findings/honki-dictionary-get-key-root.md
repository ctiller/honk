# honki roots a method call's result in its other arguments, not its receiver

`tests/stdlib/stdlib_dictionary_model.honk` (77:21) binds `let g =
d.get(F(k));` for `stdlib/dictionary.honk`'s `fn get<K, V>(d:
dictionary<K, V>&, key: K) -> V?`; `honki check` rejects it ("binding g
to a value holding references rooted at a temporary") where `K` is
`u8[..16]`. `honki/check/retroots.honk` (`call_roots`) takes a result its
callee roots in a method call's receiver as rooted in every written
argument instead, the receiver not among them, and the key, an array
given by value, is a temporary there: `d.get(mk())` (`mk() -> u8[..16]`)
is rejected so, `get(d, mk())` accepted.

The same miss accepts what §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`, Return) rejects:
with `fn get(d: dc&, key: i64) -> i64? { return d.slots[0].val; }`,
`return d.get(k);` from a function whose local is `d` is accepted, while
`return get(d, k);` is rejected ("returning a reference rooted in d").

Rooting the result at the receiver as at a written argument
(`arg_root`) was observed on a branch build to reject both and to check
the case, but also to reject `tests/stdlib/stdlib_slice_pool.honk`
(39:51, ".index_of needs a reference rooted at the array itself"), and
the case's run needs more fuel than "short" gives: it printed the oracle
with `honki run --fuel 480000000` and ran out at 100000000.
Fix: give the case `timeout: "long"` (testing.md); root a receiver's
result as a written argument's, keeping `index_of`'s exact roots; add a
reject case for the `return d.get(k);` program.
