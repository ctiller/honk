# Reject nested `with` re-binding a pool named in an outer handler's member signature

Effects §3.7 (`docs/design/03.7-capability-instances.md`) specifies that
installing a handler whose member signature names another capability's pool
(e.g. `capability Get { effect get() -> u32 in Pool.nodes; }`) counts as a
live borrow of that outer pool for the region, so a nested `with` re-binding
that pool inside it is a compile error.

`honki` (`honki/check/poolregion.honk`), `honk0`, and `honkc` currently accept
the nested `with`, allowing an outer pool index to index the inner pool out of
bounds. Implement this region check and add a reject case under
`tests/errors_tc/`.
