# honki roots an untraced call result at its first deepest argument only

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Merged values): a value that may come from several roots may be any of
them, and §5.1 rule 3 then rejects shrinking any while it is used.
`honki/check/retterms.honk` reads a returned local whose roots were
joined (`root_term`), and any block's lexical return (`note_return`), as
untraced (`RS_WILD`); `honki/check/retroots.honk` `call_roots` roots a
call with an untraced term at the deepest argument alone, the first of
equal depths. With `var x`, `var y` grow-only locals of `main`, `let r:
i64& = f(x, y, G); y.clear(); print(f"{r}");` is accepted for each of

* `fn f(a: i64[:], b: i64[:], g: i64&) -> i64& { var s: i64[:] = a; s = b; return s[0]; }`
* the same with `for i in 2 { if i == 1 { return s[0]; } s = b; } return g;`
* `apply(b) { s => return s[0]; }; return g;` with `fn apply<{F}>(xs:
  i64[:]) -> i64 { F(xs); return 0; }`

and rejected at `y.clear()` with `f(y, x, G)` or `return b[0];`.
`tests/errors_tc/funval_return_loop_pass.honk` (a block's return out of
a loop whose later pass hands it `b`) is accepted for this reason.

Keeping every argument's root for an untraced term would also root the
valid `apply(a) { s => return s[0]; }` form at `y` (its summary is the
same `RS_WILD`, as is an inferred or several-valued result's, `rs_done`);
tracing a joined
local as each parameter it names would trust roots that may stand for
more (`root()` keeps one root of a call result, its deepest argument's).
A fix needs a local's and a block return's root sets kept whole, the
block's parameter mapped through each call to the home's arguments.
Each form above needs a reject case under `tests/errors_tc/` (the case
covers a block inside a loop only).
