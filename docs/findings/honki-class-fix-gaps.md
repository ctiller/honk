# honki misses nested forms of the merged-root and aliased-parameter rules

Each accepted program below needs a reject case before a fix can land.

With `related: u8[>..<]` holding `'x'` outside a block and, inside it,
`y: u8[2]`, `c` true and `var s = y[..];`, each `s` below is followed by
`related.clear(); related.push('z'); print(f"{s}");`. `honki check`
accepts each, and `honki run` prints `z`: `s` reads the storage the clear
freed (also on main, e3a64cc72, which
has no `merged_roots`):

* `s = if !c { y[..] } else { if c { related[..] } else { y[..] } };`
* `s = { if c { related[..] } else { y[..] } };`
* `var s = { if c { related[..] } else { y[..] } };` (in place of the
  first binding)
* `s = pick(c, related[..], y[..]);`, `fn pick(c: bool, a: u8[:], b:
  u8[:]) -> u8[:] { if c { a } else { b } }`

`honki/check/roots.honk` (`merged_roots`, `reroot`) and a `let`'s binding
take each root of an `if` written directly, not of one nested in a branch
or a block, nor a call's result's roots in each argument. §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`, merged values:
branches, breaks and "returns ... take the union of candidate roots") and
§5.2 reject each at the clear, as honki does
`s = if c { related[..] } else { y[..] };`.

`honki/check/growclass.honk` (`arg_roots`) reads no argument a nested
function captures: with `mk` pushing into its parameter and
`fn f(x: i64[>..]&, y: i64[>..]&) { x.append(mk(y)); }`,
`fn outer(p: i64[>..]&, q: i64[>..]&) { fn inner() { f(p, q); } inner(); }`
called as `outer(a, a)` is accepted; §4.2 and §9.6 reject it as
`f(a, a)` is (`tests/errors_tc/construct_grow_class.honk`).

Fix: take a merged value's roots through nested branches, blocks and
call results wherever a view is bound or assigned; root a captured
argument at what its capture names.
