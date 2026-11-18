# Implicit-parameter rejection also violates block arity

`tests/errors_tc/block_implicit_it_reject.honk` requires an error naming `it`
at 14:24, but its block has two independent defects:

```honk
fn apply<{F: fn(i64) -> i64}>(x: i64) -> i64 { F(x) }
program main(args: const u8[:][:]) / {} {
    let _ = apply(1) { it + 1 };
}
```

`docs/design/language/07.6-static-function-values.md` says a block without
`params =>` takes no arguments. Thus `F(x)` is already invalid regardless
of whether the body names `it`. With that arity rule enforced, the bootstrap
compiler reports the argument error at 12:48 before checking the body. The
case then fails its positioned oracle despite rejecting the invalid program.
The cited language contract does not require prioritizing the body error.

Isolate the intended unbound-name rejection by invoking the block with zero
arguments, retaining `it + 1` and updating its counterpart to a valid
zero-argument block. Test the requirement for explicit argument names in a
separate case whose body has no name error. These acceptance changes need
independent review.
