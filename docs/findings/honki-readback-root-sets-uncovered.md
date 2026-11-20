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
3. Accepted, was rejected ("rooted at n"): `fn relink(pool:
   Node[>..]&)` storing `let n = pool[0].plain;` (narrowed) as
   `pool[1].next .= n;`, called only through `fn mid(p: Node[>..]&) {
   relink(p); }` from a `main` whose `pool` records only
   `pool[0].plain .= pool[1];`. §9.5 read-back rule 3: caller precision
   in non-recursive functions, here through the forwarding parameter.
   honki takes a callee as recursive, so without caller precision,
   when `recursive` (`honki/check/postuse.honk`) reaches 4096 functions
   from it without deciding; no spec text states that bound.
