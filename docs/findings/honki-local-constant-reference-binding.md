# Local named constants miss reference bindings in fields and optionals

`docs/design/language/03.1-scalars.md` §3.1 makes a local `let` a named
constant only when its contents are not mutated in the function body.
`honki/check/nonneg.honk`'s `let_written` sees `&x`, `excl x`, `.=`, a
call argument or receiver and a `T&`-typed `let`, but not a binding by
reference without `&` (§3.8 "Binding contexts") into a struct field
(`H { p: z }`, `p: i64&`) or an optional declaration (`var r: i64? = z;`).

With `let z = 200; let h = H { p: z }; h.p = 201; let x: u8 = 10;`,
`print(f"{z} {x + z}")` prints `201 210` (main's honki, honk0, honkc:
`201 211`). With `let n = 2; var r: i64? = n; if r != null { r = 3; }`,
`let a: i64[n] = [7, 8];` is accepted and prints `n` as 3, `a.len` as 2
(main's honki, honk0, honkc reject "array size n names a local variable").

Fix: treat any reference binding of the let (field, element, payload,
optional or reference destination) as a write, as `&x` is.
