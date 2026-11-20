# honki misses nested-fn `.push` into captured ref arrays and 2+-level nested block stores

`docs/design/language/05.1-grow-only-arrays.md` (§5.1) and
`docs/design/language/07.6-static-function-values.md` (§7.6) forbid shrinking
an array while a reference stored into an outer holder remains live.

Two remaining gaps in `honki/check/blockstore.honk`:

1. **Nested fn `.push` into captured ref array (`bs_nested`):**
   `var hs: i64&[>..] = []; fn put(p: i64&) { hs.push(p); } each(arr[..]) { p => put(p); }; arr.clear(); arr.push(99); print(f"{hs[0]}");`
   is accepted (`honki check` exit 0) because `bs_nested` passes `by_ref = false`
   to `bs_nested_rhs` on `push`/`append`/`resize` even when the element type is
   a reference.
2. **2+-level nested trailing blocks (`bs_into`):**
   `each(arr[..]) { p => twice(1) { i => twice(1) { j => h.r .= p; }; }; }; arr.clear();`
   is accepted (`honki check` exit 0) because `bs_into` propagates a store only
   one enclosing block level (`ob`), dropping stores across 2+ nested blocks.

Fix: pass `by_ref` based on whether the array element type is a reference or
optional reference in `bs_nested`, propagate `bs_into` / `BD_CAP` snapshots
transitively across arbitrarily nested blocks, and add rejection cases.
