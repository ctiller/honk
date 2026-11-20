# honki accepts `.=` on a parameter of type `T?&`

`docs/design/language/07.1-declarations-and-generics.md` (§7.1):
"Parameters are immutable `let` bindings by default";
`docs/design/language/03.8-references.md` (§3.8): "`let` on a reference
variable prevents rebinding", "Rebinding (`.=`) ... Valid on reference
variables, fields, and elements", and "references to references do not
exist".

`fn set(p: Cell&?&, v: Cell&) { p .= v; }` is accepted by `honki check`.
With `var o: Cell&? = null; set(o, cells[0]); print(f"{o == null}");`
`honki run` prints `true`. With `struct Head { tag: i64, link:
Head&<u16>? }`, `let o: Head? = null; set(o, others[0]);
heads[0].link .= o;` (`set` over `Head?&`) is rejected at the `.=` into
the link, "this reference is rooted at others": the checker records the
call as giving `o` the argument's root (`null_let` in
`honki/check/relref.honk` then judges `o` by that root), while the run
leaves `o` null. honkc rejects `p .= v`, "cannot rebind let p". The
generic `fn put<T>(p: T&, v: T) { p .= v; }`, given the same `let o:
Head? = null` (`put(o, others[0]); heads[0].link .= o;`), is accepted
(the run prints `1`); main stopped there with "honki does not define
this yet" (8:22). Both readings below reject it, so this accept is wrong
under either.

The spec text does not say which `.=` this is:

* (a) it rebinds `p` itself, an immutable `let`: rejected at the `.=`;
* (b) it rebinds the caller's optional through `p`: `honki run` must
  then print `false` above, and passing a `let o` meets §3.8's `let`
  rule at the call.

A reject case for the chosen reading (and, under (b), an ok case
printing the rebound optional) is needed before honki changes.
