# An interpolated hole whose expression gives no value

`docs/design/language/03.7-strings.md` §3.7 has each `{expr}` of an
interpolated literal rendered in its text form. It does not say what a
hole is whose expression gives no value, such as a block that only
returns: `f"{ { return 1; } }"`.

`honki/check/formats.honk` accepts it:
`fn f() -> i64 { let s: u8[] = f"{ { return 1; } }"; return 2; }` checks
and runs under `honki`. `honk0` and `honkc` reject it at the hole: `the
interpolated literal cannot render a value of type void`.

Options: a hole's expression must have a value to render, so the literal
is rejected, as the compilers do; or an expression that never completes is
of type never (§7.3) and the hole renders nothing, control having left, as
`honki` does.
