# honki evaluates a typed constant's shifted complement as negative in a size

`docs/design/language/03.1-scalars.md` (§3.1): an `int` constant adapts
to the storage type its use demands (`let ALL = ~0;` is `255` as a
`u8`), and a named constant may supply array sizes and fill counts
(`docs/design/language/03.3-the-array-family.md`). In `program main`
(importing `os`, declaring `Stdio` and `Foreign`),
`let K: u8 = ~0 >> 4; print(f"{K}");` prints `15`, but
`let K: u8 = ~0 >> 4; let a: i64[K] = [0; K]; print(f"{a.len}");` is
rejected at the fill count, "array fill count cannot be negative"; a
global `let K: u8 = ~0 >> 4;` used the same way is rejected too. Both
should print `15`.

`honki/check/consts.honk` (`const_int`) computes `~0` as the `i64` `-1`
and shifts that, since `const_type` gives the untyped operand no type;
a typed constant's complement is taken at its type only when it is the
whole initializer (`complement_fit`).

Fix: evaluate a typed constant's initializer at its declared type
throughout (the complement within the type's width before the shift),
and add an ok case.
