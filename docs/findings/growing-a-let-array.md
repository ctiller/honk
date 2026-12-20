# Whether a `let` resizable array may grow is not stated

`docs/design/language/04.4-assignability.md` §4.4 says:

> `let` prevents whole-variable or whole-field reassignment. A local's
> contents remain mutable unless the type is `const T` or the local is used
> as a compile-time named constant (`let xs = [1, 2, 3]; xs[0] = 9;` is
> valid in a function body, §3.1, §9.5)

`docs/design/language/09.5-writability.md` §9.5 says "Whole-variable
reassignment is governed by `let` vs `var` (§4.4)", and gates growth only
through rights: "a resizable array's growth needs `const append` or
`append`". Neither says whether growing a `let` array reassigns the
variable or changes its contents:

```honk
fn f(g: i64[>..]) -> i64 { g.push(7); return g.len; }   // a by-value parameter
let x: i64[>..] = [1];
x.push(2);                                             // a local
```

Question: is `push` (or another growth or shrink) on a `let` local or a
by-value parameter of a resizable array allowed?

honki refuses both ("cannot assign to let g"): honki/check/places.honk
counts a growing method as a write to the variable itself. honkc accepts
both. The reviewer's probes are q13_push_let.honk (the parameter) and
q14_push_letlocal.honk (the local). honkc is left as it is until this is
settled.
