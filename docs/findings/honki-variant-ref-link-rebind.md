# honki rejects `.=` on a self-relative link reached through a variant reference

`honki/check/rebind.honk` types `c.next` as `()` when `c` is a variant
reference and `next` a self-relative link, so `honki check` rejects

```honk
enum S { Nil, Cons { v: u8, next: S..&<u16>? } }
fn link(c: S.Cons&, t: S..&) { c.next .= t; }
```

with "`.= rebinds references; the target has type ()`" (5:32), the same for
a `Cons &c` match binder. `docs/design/language/03.9-relative-references.md`
lets fixed-width links be updated via `.=`; `honk0` and `honkc` accept and
run it. A scalar field of the same payload (`c.w = 3`) is accepted. Fix:
type the field through the variant reference as for a struct reference.
