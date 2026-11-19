# Root and limited-array verdicts no acceptance case pins

`honki` judges the programs below as the cited spec text says, but no
case under `tests/` covers them, so nothing fails if the verdict
changes. Each needs the acceptance case named.

* `docs/design/language/09.2-roots-and-depth-check.md` Return: a call's
  reference result is not rooted in a scalar argument. With global
  `let G: i64[>..] = [10, 20];`,
  `fn at(uc: i32) -> const i64& { return G[(uc & 1) as i64]; }` and
  `fn get(uc: i32) -> const i64& { return at(uc); }`, `get(1)` prints
  `20`. Needs an ok case.
* §9.2 (parameters inherit roots from each call site): with
  `fn store(pool: Cell[>..]&, r: i64&) { pool.push(Cell { v: 1, link: r }); }`
  and `fn mid(p: Cell[>..]&, q: i64&) { store(p, q); }`,
  `mid(pool, pool[0].v)` is accepted and `mid(pool, other[0].v)` is
  rejected at the link. Needs an ok case and a reject case.
* `docs/design/language/07.9-return-from.md`: `return x from outer` in a
  block of `h` reached through another generic function's block that
  passes `outer`'s parameter on (`mid(a) { x, y => return x from outer; }`
  with `fn mid<{F}>(p: i64&) { h(p, p) { x, y => F(x, y); }; }`) is
  accepted. Needs an ok case.
* §9.2 Rebinding and loops: the null-initialized optional of
  `tests/lifetimes/prebind_loop.honk` is judged by its own declaration,
  so a body that also declares an inner `{ let last .= other[0]; }`, or
  rebinds variables `lastx` or `xlast`, is accepted as that case is.
  Needs an ok case.
* `docs/design/language/06.4-control-expressions.md` rule 7: at an owned
  array destination, `let z: u8[>..] = if c { s } else { mk() };` (`s` a
  slice, `fn mk() -> u8[>..]`) is accepted and copies the branch taken.
  Needs an ok case.
* `docs/design/language/05.3-limited-arrays.md`: a reference into a
  limited array used after the array's `pop` is accepted. Needs an ok
  case; `docs/findings/honki-limited-retained-reference.md` covers its run.
