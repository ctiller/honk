# honki misses `const`-element array qualification on direct call indexing

`docs/design/language/09.5-writability.md` (§9.5) and
`docs/design/language/03.2-structs.md` (§3.2) preserve element `const`
qualification across reference returns.

In `honki/check/places.honk`, direct indexing of a call returning a reference
to a `const`-element array (`type Frozen = const Cell; fn get(a: Frozen[2]&) -> Frozen[2]& { return a; }`
followed by `get(a)[0].n = 9;`) is accepted (`honki check` exit 0) because
`elems_const` (`honki/check/places.honk:252`) uses `decl_emask` (which only
handles `Ident`/`Dot`) rather than `expr_emask`.

Fix: consult `expr_emask` in `elems_const` when `x` is a `Call` (or non-place
expression), and add a rejection case.
