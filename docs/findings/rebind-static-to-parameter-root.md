# honki and honk0 accept rebinding a static-bound slice variable to a parameter's root

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`) specifies
that a parameter's root carries the call site's scope depth (deeper than
static data), so rebinding a static-bound variable to a parameter's root is a
compile error.

Currently both `honki` and `honk0` accept:

```honk
fn last(xs: const (const u8[:])[>..]&) -> const u8[:] {
    var r: const u8[:] = "s"; for x in xs { r = x; } return r;
}
```

Fix `honki` (and `honk0`/`honkc`) to reject rebinding a static-bound variable
to a parameter's root and add a reject case under `tests/errors_tc/`.
