# Open question: the root of a reference field read out of a call's result

`tests/errors_tc/holder_param_callee_grow.honk` (listed in
`tests/baseline/honki.txt`) needs `let r .= id(v).r; r.push("zzzzzzzz");`
in `g(v: H)`, with `struct H { r: append u8[][>..]& }` and `fn id(h: H)
-> H { h }`, to grow what the caller's `v.r` points into (`ws`), so that
`ws.push(mk(H { r: ws }))` is rejected (§4.2, §1.3(4)).
`tests/lifetimes/holder_param_summaries.honk` (ok) uses the same
`id(v).r` form and expects its growths to be "of the arrays those
references point into ... and of nothing else".

The spec does not say what `id(v).r` is rooted at:
`docs/design/language/09.2-roots-and-depth-check.md` lists field
projection and temporary roots as unspecified design debt, and its
Temporaries section makes a call result a temporary without saying where
the reference fields a temporary holds point. `honki/check/postuse.honk`
(`grown_param`) therefore does not follow such a local, and the case
stays failing.

Options (no pick):

1. Rooted at what the callee's returns give it (a return summary per
   call site, §9.2 "parameters inherit roots from each call site"):
   `id(v).r` leads where `v.r` does; `pick(h, o) -> H { o }` leads where
   `o.r` does only.
2. Rooted at the roots of every argument's reference fields of that type
   (an inexact read-back, §9.5): `pick(v, o).r` may be `v.r` or `o.r`,
   so growth through it is rejected when either is under construction.
3. Unknown, so growth or a store through it is rejected wherever any
   storage of its type is under construction (§4.2: "cannot be proven
   to target distinct arrays").

Each option needs ok and reject cases for `pick`-like callees.
