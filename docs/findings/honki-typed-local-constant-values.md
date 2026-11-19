# honki loses typed local constant values

`docs/design/language/03.1-scalars.md` §3.1 makes an unmutated `let` with
a constant initializer a named constant, including an annotated binding.
`docs/design/language/03.3-the-array-family.md` §3.3 permits it in sizes
and fill counts. These bodies, in `program main` importing `os` and
declaring `Stdio` and `Foreign`, should print `5` and `251` respectively:

```honk
let K: u8 = 5;
let M = K;
let a: i64[M] = [0; M];
print(f"{a.len}");
```

```honk
let K: u8 = ~4;
let a: i64[K] = [0; K];
print(f"{a.len}");
```

At `cd7d3b05`, both `honki check` and `honki run` reject the first with
"array size M names a local variable, not a constant" and the second with
"array fill count cannot be negative". Neither binding is mutated.

`honki/check/consts.honk`'s `int_shape` recognizes a local identifier only
when `cadapt` is true, excluding typed constant aliases. Its `const_int`
reevaluates a local's initializer without retaining the binding's storage
type; `~4` then becomes `-5` instead of the stored `u8` value `251`.

Separate constant eligibility from adaptation and retain the checked value
at its declaration, including its storage width and lexical bindings.
