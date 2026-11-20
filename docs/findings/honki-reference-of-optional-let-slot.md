# honki binds `let r = &o` of an optional to the optional's slot

`docs/design/language/03.8-references.md` (§3.8): "Taking `&` of a
reference returns the stored reference (references to references do not
exist)". So `let r = &o;` for an optional `o: Cell&?` holds what `o`
held when `r` was bound, and a later `o .= ...` does not move `r`.

`honki` instead lets `r` follow `o`'s slot (`honki/check/stmt.honk`,
`honki/run/`):

* `var o: Cell&? = cells[1]; let r = &o; o .= cells[2]; if r {
  print(f"{r.v}"); }` with `cells` holding `v` 1, 2, 3 prints `3`; per
  §3.8 it prints `2`.
* `var h = H { a: cells[1] }` with `struct H { a: Cell&? }`: `let r =
  &h.a; print(f"{r .== cells[1]}")` prints `false`; per §3.8 `true`.
  Written directly, `&h.a .== cells[1]` prints `true`
  (`identity_ref` in `honki/check/elementwise.honk`, `identity_of` in
  `honki/run/eval.honk` load it).

No acceptance case binds `&` of an optional and rebinds the optional or
compares the binding; ok cases are needed before honki changes.

Fix: bind `let r = &o` (and a `&` of an optional field or element) as
the optional it loads, in the checker and the run, as the identity
operands are.
