# A signed atomic's `add`

What the spec says: `docs/design/language/11.1-modules-and-globals.md` §11.1 gives an atomic "`wrapping_add(v)` (signed; no `add`) / `add(v)` (unsigned)".

What the tests and compilers do: `tests/globals/atomic_globals.honk` (expect: ok) calls `add` on an `atomic hits: i64`, as do `tests/globals/global_init_atomic_load.honk`, `tests/stdlib/stdlib_slot_pool_builder.honk` and others. honki, honkc and honk0 accept it, and none of them has `wrapping_add` on an atomic.

Question: is `add` on a signed atomic an error, as the text reads, so that the tests and the compilers must change?
