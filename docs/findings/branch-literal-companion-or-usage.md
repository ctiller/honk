# Which type a literal branch takes when its companion's and the usage's differ

```honk
fn returned(c: bool, x: u8) -> i64 {
    return if c {
        x
    } else {
        300
    };
}
```

honki rejects this: "constant 300 does not fit u8". honkc accepts it, and
`returned(true, 5)` and `returned(false, 5)` give `5` and `300`. Both do the
same for `let y: i64 = if c { x } else { 300 };`.

What the text says, in `docs/design/language/06.4-control-expressions.md`
(§6.4, Branch type unification): the branches "unify with each other and with
their usage context to select the minimum common shape", and rule 1, "Literal
branches adapt to companions and usage (`if c { x } else { 0 }` takes `x`'s
type; ...)". Rule 6 has a construct whose every branch is a literal adapt to
its usage; here one is not.

`tests/coverage/tcf_branch_literal_param_overflow.honk` rejects 300 beside a
`u8` branch, but its construct has no declared destination type.

Question: where the companion branch is `u8` and the usage is `i64`, does the
literal adapt to `u8`, so that 300 is an error, or to `i64`, with the `u8`
branch widened (§6.3)?
