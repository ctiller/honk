# honki judges a store through a narrowed optional local against its own slot

Language §3.8 (`docs/design/language/03.8-references.md`: within the
guarded scope the optional narrows to a transparent `T&`) and §9.2
Store (`docs/design/language/09.2-roots-and-depth-check.md`). With
`struct Cell { key: i64 }`, `struct K { r: Cell&? }`, `var outer = K {
r: null };` in `main` and, in an inner block, `var loc: Cell[>..] =
[Cell { key: 7 }]; var v: Cell&? = null; v .= loc[0];`, `honki check`
accepts `let x: K&? = &outer; if x { x.r .= v; }`, which keeps a
reference into `loc` in `outer` past the block, while `outer.r .= v;`
there is rejected ("storing a reference rooted at v").
`honki/check/rebind.honk` (`rebind_slot`) takes the destination from
`store_dest` on `x`, which `honki/check/destroot.honk` (`dest_owner`)
roots at `x`'s own slot, in the same block as `loc`; its `Dot` branch
reads a narrowed optional's recorded roots, but `rebind_slot` passes
the object `x`, not the field.

`tests/errors_tc/nested_fn_reused_reset.honk` stores the same way
(`let x = h; if x { x.r .= v; }` in a loop), and is rejected only by the
loop's-end judgment of `honki/check/loopdest.honk` (`h` is declared
null); honki accepts that case declared `var h: K&? = &outer;`, and with
`let x: K&? = &outer;` in the loop in place of `let x = h;`.

Each program needs a reject case under `tests/errors_tc/`.
