# Non-fixed linear arguments are rejected as implicit copies

`docs/design/language/04.1-values-and-passing.md` and
`docs/design/language/09.8-linear-resources.md` move a linear value into a
by-value argument. `honki/check/array.honk` rejects this program at `a`:

```honk
tracked struct Parcel { bytes: u8[], discharge requires true; }
fn take(p: Parcel) {}
program main(args: const u8[:][:]) / {} {
    let a = Parcel { bytes: "ax" };
    take({ a });
}
```

The diagnostic says `a is not fixed-size and is not copied implicitly` and
recommends `copy(a)`, which linearity forbids. Adding `by runtime_check()`
to the argument also rejects. Both forms reject on main as well.

`no_implicit_copy` treats `non_fixed(g, t)` as requiring a copy even when
`linear(g, t)` holds. Permit the ownership transfer while retaining the
linear-use and lifetime checks.
