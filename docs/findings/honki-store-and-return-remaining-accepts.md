# honki accepts three invalid store and return shapes (§4.1, §7.1, §9.2, §9.5)

`honki check` still wrongly accepts these three programs, which language §4.1,
§7.1, §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`), and §9.5
reject:

* `fn mk() { var a: i64[2] = [1, 2]; return a[0..1]; }` (inferred return type
  returning a slice of a local array, §7.1, §9.2);
* `fn f(a: Node&, x: i64&) { var r: Node& = a; r.p .= x; }` called as
  `f(a1, x)` with `x` inner (§4.1, §9.2 Store);
* `fn tricky(d: (B&)[:], s: (B&)[:], x: B&)` with body `s[0] .= x; d[0] .= s[0];`
  or `d[0] .= s[0]; s[0] .= x;` called once or twice (`d` viewing only the outer
  array, `x` inner, §9.2 Store, §9.5 rule 2).

Fix: reject each in `honki/check/` and add acceptance rejection cases under
`tests/errors_tc/`.
