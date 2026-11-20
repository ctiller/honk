# honki takes a null `let` lent to a reference parameter as provably null

`honki/check/relref.honk` (`null_let`) stores a `let o: T? = null` into a
relative link without a root check. §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`): "Stores through a
reference to a variable's slot (§3.8) assign the variable even when
declared `let`". With `fn set(p: Head?&, v: Head?) { p = v; }`,
`let o: Head? = null; set(o, others[0]); heads[0].link .= o;`
(`Head { link: Head&<u16>?, tag }`) is accepted and `honki run` prints
`others[0].tag`; main reported "does not define this yet". The same holds
for a generic `put<T>(p: T&, v: T) { p = v; }` and for
`let r: Head?& = o; set(r, ...)` (whose run ends stuck). honkc rejects
the calls ("cannot pass Head? as Head?&"). A reject case is needed. Fix:
treat the `let` as provably null only while it is never lent to a
reference parameter or bound by reference.
