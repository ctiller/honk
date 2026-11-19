# Store and return verdicts no acceptance case pins

Each program needs a reject case under `tests/errors_tc/`. `honki check`
rejects these (sections of the language, §9.2 being
`docs/design/language/09.2-roots-and-depth-check.md`):

* `fn sub(var g: G) -> const i32[:] { let es: i32[2] = [1, 2]; g.e = es;
  return g.e; }`, `G { e: const i32[:] }`: 2:71 "returning a reference
  rooted in es". §9.2 Return; §4.1 (an array at a slice destination is
  "viewed").
* `fn f(h: Holder&, x: i64&) { h.node.p .= x; }` called with a local `h`
  of an outer `n` and an inner `x`: at `x`, "storing a reference rooted
  at x, which does not outlive the destination". §9.2 Store ("caller
  storage behind a parameter").
* top-level `fn stash(p: u8[:]&, keep: K[>..]&) { keep.push(K { p: p }); }`
  as `stash(rows[0].s, keep)`, `rows: Row[>..<]`: at `p`, "storing a
  reference into p, which holds a grow-shrink array". §5.2 ("may never
  be stored").
* `loc.push(copy_of(tops[0]).b[0])`, `copy_of(t: Top) -> Top { t }`,
  `tops` holding `Top { a: mine, b: theirs }`, both `Cell[>..<]`: at
  `copy_of`, "storing a reference into mine" (wording:
  `honki-pushed-literal-one-root.md`). §5.2.

It accepts these, which the same sections reject:

* `fn mk() { var a: i64[2] = [1, 2]; return a[0..1]; }` (§7.1, §9.2).
* `fn f(a: Node&, x: i64&) { var r: Node& = a; r.p .= x; }` as `f(a1, x)`,
  `x` inner (§4.1, §9.2 Store).
* `fn tricky(d: (B&)[:], s: (B&)[:], x: B&)` with body `s[0] .= x; d[0]
  .= s[0];`, or `d[0] .= s[0]; s[0] .= x;` called once or (`d` viewing
  only the outer array) twice, `x` inner (§9.2 Store; §9.5 rule 2).
* `fn put(dst: i64[:][:], s: i64[:]) { dst[0] = s; }` as
  `put(saved[..], local[..])`, `local` inner (§9.2 Store).
