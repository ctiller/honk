# honki evaluates equality on string literals by fresh slice identity

`docs/design/language/03.7-strings.md` defines string literals as static read-only `const u8[:]` byte slices, and `docs/design/language/04.5-equality-and-comparison.md` defines structural equality on aggregates containing slices via slice equality.

In `honki/run/text.honk` (lines 30-38), evaluating a `StrLit` node allocates a brand-new heap block `alloc(st, bytes.len)` on every execution instead of referencing deduplicated static data. In `honki/run/equality.honk` (lines 83-85), `Slice` equality inside `same_value` delegates to `same_place(st, sx, ox, sy, oy, true)` (identity of `(storage, offset, len)`). Consequently, two structs each initialized with `"abc"` compare unequal (`false`) under `==` in `honki`.

Fix: back string literals with static storage keyed by literal content/token in `honki/run/text.honk` and align slice equality semantics with `docs/design/language/04.5-equality-and-comparison.md`.
