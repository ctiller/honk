# Reference checker keeps a fact read through a struct's reference field

`honki/check/afwrite.honk`'s `writers` counts other writable parameters as
writers of a local only when that local is itself a reference parameter.
A by-value struct parameter holding a reference field reaches the same
place, so a write through another parameter leaves a fact on it standing,
against `docs/design/04.2-proof-automation.md` (a fact holds while the
places it reads are unchanged). `honki check` exits 0, and `honki run`
ends in `index 100 out of bounds`, on:

```honk
struct H { r: const i64& }
verified(abortfree) fn f(h: H, w: i64&, a: const i64[:]) -> i64 {
    if 0 <= h.r && h.r < a.len { w = 100; return a[h.r]; }
    0
}
// called as f(H { r: &x }, &x, a), a.len == 2
```

Read and write borrows may alias (`docs/design/language/09.6-borrow-rights.md`).
Fix: a parameter holding a reference counts like a reference parameter in
`writers`; a rejection case.
