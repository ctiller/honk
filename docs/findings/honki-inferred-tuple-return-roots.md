# honki checks no roots on an inferred function's first multi-value return

`honki/check/infer.honk` (`first_return`) checks no roots when an inferred
result's first return gives more than one value. honki accepts
`fn pair() { var t: i64 = 1; var u: i64 = 2; return &t, &u; }` and, with
`t` and `u` locals, `let x, y = both(t, u); return x, y;`; `honki run`
gets stuck on both. Language §7.1
(`docs/design/language/07.1-declarations-and-generics.md`) and §9.2
Return reject returning references rooted in the function's locals.

Fix: run the return-root check (`check_return_root`) on a first
multi-value return too; add reject cases.
