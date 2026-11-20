# honki takes references copied out of a grow-shrink array as into it

`tests/stdlib/stdlib_sort.honk` (`check_references`) sorts
`refs: (Rec&)[>..<]`, whose elements are references into the grow-only
`pool`, with `stable_sort(refs) { a, b => a.key < b.key }`.
`stdlib/std/sort.honk`'s `stable_sort` copies the slice's elements with
`tmp.append(xs)`. Language §5.2
(`docs/design/language/05.2-grow-shrink-arrays.md`): "References or
slices retrieved from fields, elements, or globals never point into a
grow-shrink array's elements"; the copies point into `pool`.

`honki check` rejects the case at `stdlib/std/sort.honk` 334:16:
"storing a reference into xs, which holds a grow-shrink array". The
message comes from `honki/check/gsstore.honk` (`gs_scan`), which counts
`append` of a parameter given a grow-shrink view as a store of it.

Three blockers, in order:
1. That store: `append(xs)` copies xs's elements; only `push(xs)` stores
   xs (fix: drop `append` from `gs_scan`'s store forms).
2. Then `honki check` rejects `d[k] .= if take_r { r[b] } else { l[a] };`
   in `sort_merge` (T = Rec&) at 254:9: ".= binds a reference: the value
   must name storage". §3.8 (in generic code `.=` assigns a type
   parameter's value without dereferencing) and §9.2 Merged values settle
   it as valid. Fix: in `honki/check/rebind.honk` (`rebind_slot`), take an
   `if` whose two branches name storage, rooted at both.
3. With both fixes the check passes, but `honki run` of the case stops
   with "honki: out of fuel" at its default 100,000,000, five times the
   20,000,000 `honki/driver/suite.honk` (`fuel_of`) gives a case with no
   `timeout`. What a `timeout` means in honki fuel is unstated
   (`docs/findings/case-timeout-fuel-unstated.md`), so the case stays
   failing, and fixes 1 and 2 wait: neither alone turns a listed case.
