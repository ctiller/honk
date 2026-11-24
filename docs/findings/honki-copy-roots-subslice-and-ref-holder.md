# `honki` misses copy-root propagation for subslices, ref-to-holder field slices, and array-of-slices (§5.1, §9.2)

In `honki/check/destroot.honk`, `viewed_contents` and `value_roots` do not peel
subslice expressions (`Slice`), array indexing (`Index`), or reference-typed
holder bases (`g.nref[d.obj]`), and `value_roots` skips non-place call
arguments (`!is_place`). Four related cases are still accepted by `honki` while
rejected by `honk0` and `honkc` at `a.clear()`:

1. Subslice passed to call: `bx = first(hb.bs[0..1]);`
2. Indexing a subslice of a field slice: `var bx = hb.bs[0..1][0];`
3. Indexing a field slice through a reference: `let r = &hb; var bx = r.bs[0];`
4. Indexing a slice element of an array: `var sls = [arr2[..]]; if c { sls[0] = arr1[..]; } var bx = sls[0][0];`

Fix: peel `Slice`, `Index`, and holder references in `viewed_contents` (and
handle `Slice` call arguments in `value_roots`) in `honki/check/destroot.honk`,
and add rejection cases under `tests/errors_tc/`.
