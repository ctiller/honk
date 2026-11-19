# honki roots a dictionary lookup's result in its key argument

`tests/stdlib/stdlib_dictionary_model.honk` (77:21) binds
`let g = d.get(F(k));`, where `stdlib/dictionary.honk`'s
`fn get<K, V>(d: dictionary<K, V>&, key: K) -> V?` returns
`d.slots[i].val`, a reference into `d`'s storage, and `F(k)` is a
by-value key built for the call. Language §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`, Return and
Temporaries) roots that result in `d`, the caller's local, so binding it
is valid whatever the key is.

`honki check` rejects the binding: "binding g to a value holding
references rooted at a temporary, which does not outlive it". The
temporary is the call's key argument: the result is taken as rooted in
it. Which of `honki/check/retroots.honk`'s result terms for `get` (or
the fallback of every argument's root) names the key was not isolated.

Fix: find why `get`'s summary gives its result the `key` parameter's
root (the index `i` it computes from `key` is a scalar, §9.2), and root
the result in `d` alone; then the case binds `g` to `d`'s storage.
