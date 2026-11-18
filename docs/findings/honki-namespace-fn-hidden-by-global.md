# honki: a global variable hides a namespace's own function in its files

In a file of `namespace m;`, a name is looked up in `m` before the global
namespace (`docs/design/language/11.1-modules-and-globals.md#11.1`, Scopes 3),
and means its innermost declaration whatever its kind. `honki/check/expr.honk`
(`check_ident`, global before function) and `honki/check/operators.honk`
(`fn_named`: `find_global(...) < 0 && find_fn(...) >= 0`) let a global `let`
of the name win over `m`'s function regardless of namespace rank.

Evidence (both `main` and this change's honki; `honkc check` rejects both):

```honk
// m.honk
namespace m;
fn K() -> i64 { 3 }
pub fn f() -> i64 { -K }        // honki runs: -4; honkc: cannot negate a value of type fn
// root: import .m; let K: i64 = 4; program main ... { print(f"{m::f()}"); }
```

With `let v = K; v` in `f`, honki prints 4 (honkc: function values cannot be
stored). Fix: rank the global variable against the function by namespace
(`rank_look`) and take the better, as `find_fn` ranks functions; add these as
rejection cases.
