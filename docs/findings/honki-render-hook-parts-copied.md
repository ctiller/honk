# honki renders some reference-taking hook arguments from a copy

`docs/design/language/03.7-strings.md` (§3.7): "An overload taking `T` by
reference receives the storage holding `T` (preserving writability, §9.5)".
`honki run` hands such a hook a copy in these places (each statement's
output line, prefixed by its source line, observed in a copy of the case):

* `tests/lifetimes/format_reference_pointees.honk`: a part of a value
  rendered through a reference parameter: `arrays(sa)` (line 138,
  `S[2]&`, hook `S&` counts each element up) leaves `sa` at `11 21` where
  the case expects `12 22`; likewise `outer(ob)` (`100`, expects `101`),
  `slices(q)` (`Q { a } Q { a }`, expects `Q { a } Q { b }`), `links(t)`.
  A scalar through `u16&` (`scalar(n)`) is written as expected.
* `tests/codegen/rendered_reference_results.honk`: the reference
  `views.push(h[..])` returns (line 176) renders `0`, not `4`, and is not
  re-pointed (`4 4`, expects `4 2`); `get_p()` (line 181) renders
  `P { 1, 2 }`, expects `P { 1, 9 }`.

`honki check` accepts both programs; the outputs differ in the run
(`honki/run/text.honk` renders holes).

Fix: hand each such hook the storage the reference names.
