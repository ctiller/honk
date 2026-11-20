# honki verdicts on read-back root sets no case pins

Each program needs an acceptance case under `tests/`; `honki` now gives:

1. Rejected, was accepted: in `fn put_first<T>(xs: T[:], v: T)`
   instantiated with `T` an `in Pools.pool` link, storing the parameter
   itself, `xs[0] .= v;`, when a call gives `v` `&Pools::spare()[0]`;
   and the same store reached through `fn fwd<T>(xs: T[:], v: T) {
   put_first(xs, v); }` called with it (each "a relative reference in
   Pools.pool must point into Pools.pool", at the store). §3.9
   (`docs/design/language/03.9-relative-references.md`): generic code
   operates on plain references and re-encodes on writeback, so the
   reference stored must point into the pool.
