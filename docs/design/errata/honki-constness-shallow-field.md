# honki rejects writes through a reference field under a read-only argument

Language §9.5 makes `b.r.n = 7` valid even through a read-only `b` when
`r` is a non-`const` reference, but `honki/check/constness.honk` counts
every write whose root is a `T&` parameter as a write through it, fields
loaded by reference or slice included. With
`struct N { n: i64 } struct Box { r: N& }`, `fn setn(b: Box&) { b.r.n = 7; }`
called as `setn(b)` from `fn g(b: const Box&)` is rejected at the `b`
("cannot assign through this path"), though `honk0`, `honkc` and `honki`
before this change print 7; `struct Box { s: i64[:] }` with
`b.s[0] = 5` is the same. Fix: count only writes whose path passes
through no reference or slice loaded from a field.
