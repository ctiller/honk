# Remaining gaps in nested-block store/shrink tracking and multi-return const-element arrays

Two localized gaps remain in `honki/check/blockstore.honk` and `honki/check/places.honk`:

1. **`honki/check/blockstore.honk` (`bs_nested`, `bs_nested_rhs`, `bs_snap_name`)**:
   - A nested function storing its parameter inside a struct literal (`fn put(p: i64&) { h = H { r: p }; }`) called from a trailing block is missed because `bs_nested_rhs` only inspects `bs_root_tok` (returning `-1` for `StructLit`).
   - Chained nested functions (`fn put2(q: i64&) { h.r .= q; } fn put1(p: i64&) { put2(p); }`) called from a trailing block are missed because `bs_nested` does not map arguments through `put1`'s parameters.
   - An inner trailing block calling a nested shrinker (`for x in arr[..] { each(1) { i => twice(1) { j => popit(); }; }; }`) is missed because `bs_snap_name` only searches the inner block's own `snaps`.

2. **`honki/check/places.honk` (`expr_emask`)**:
   - A multi-return call returning a `const`-element array (`type Frozen = const Cell; fn mk() -> Frozen[2], i64 { ... }` unpacked via `var x, y = mk(); x[0].n = 9;`) loses the element `const` mask because `expr_emask` only checks `fd.rets.n == 1`.

Fix: handle struct-literal RHS, transitive nested-fn parameter mapping, and enclosing block snaps in `blockstore.honk`, handle multi-return slots in `expr_emask`, and add rejection cases for each.
