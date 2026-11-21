# honki verdicts from the resizable binder, match join, variant literal and returned-local copy rules that no case pins

The reference checker now gives these verdicts; main's differ. Each
needs an acceptance case (`honki/check/patterns.honk`,
`honki/check/rebind.honk`, `honki/check/nrvo.honk`).

Rejected, `cannot bind the payload of resizable E by reference`
(`docs/design/language/08-adts-in-use.md` §8.1, §3.5), with
`enum E { A { xs: i64[>..] }, B }`: `match &r { A &a => .. }` over
`var r: E..`; `match r { A &a => .. }` over a parameter
`r: const E..&`; `match mk() { A &a => .. }` over a call's `E..`.

Rejected, `cannot assign through this path` (§6.4 rule 7, §9.5): a write
through `let s = match k { 0 => a[..], _ => { b } };`, a block arm
giving a const global array `b`.

With `struct H { x: i64, r: R.. }` and
`enum R { A { v: i64, p: i64&<u32>? }, B { items: i64[>..] } }`, an
assigned variant literal's link was "does not define this yet" (§3.9):

* accepted, printing `5`: `fn set(h: H&) { h.r = R.A { v: 1, p: h.x }; }`
  called with a local `H`;
* rejected, `must point within the same root`: `h.r = R.A { v: 1,
  p: o.x }` with `o` another local `H` (also in a loop body, and with an
  inner block's `h` shadowing the outer one at `k.r = ...`), `p: y` with
  `y` a `let` local, and `set(h, o)` storing `o.x` into `h.r`.

A function returning different locals (§7.3, §3.9, §6.6), with
`struct Cell { id: i64, neighbors: (Cell&<u32>)[..4] }`:

* rejected, `copying a value of type Cell[>..]`: two `var a: Cell[>..]`
  in sibling scopes each returned; `return a;` beside a tail `b`;
  `return a` and `return b` inside a `for` and a `while`; a generic
  `pick<T>` returning `a` or `b: T[>..]` instantiated at `Cell`;
* run output: a tail `b` that `defer b[0] = 99` writes is returned as
  `2`, not `99`; of `struct S { id: i64, xs: i64[>..] }` locals `a`, `b`
  with `defer a.xs[0] = 99`, `pick(true).xs[0]` is `1`, not `99`.
