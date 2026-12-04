# honki mishandles zero-sized array elements in views and range checks

`docs/design/language/03.4-placement-rules.md` governs valid element types and placement for arrays and slices, including zero-sized types such as `()`.

Three places in `honki` disagree or crash on zero-sized array elements:
1. `honki/check/decls.honk`: fixed array (`line 208`) and slice (`line 215`) resolution call `elem_size_ok(g, a, src, pos, e)`, whereas resizable array (`TK.Arr`) resolution at line 196 omits `elem_size_ok`, permitting types such as `(i64[0])[>..]` that fail fixed/slice placement checks.
2. `honki/check/array.honk`: line 312 calls `unsupported(g, pos, "shrinking an array of zero-size elements")` on shrink operations such as `resize`.
3. `honki/run/indexing.honk`: `range_index` lines 118-126 divide and take modulo by element byte stride `es` (`(c.o - base) % es`, `(c.o - base) / es`), dividing by zero when `es == 0`.

Fix: decide consistently across `honki/check/decls.honk` and `honki/check/array.honk` whether zero-sized elements are allowed in arrays/slices, and handle `es == 0` in `honki/run/indexing.honk` without division by zero.
