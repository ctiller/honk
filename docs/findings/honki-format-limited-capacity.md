# Reference interpreter lets format overfill a limited array

`format(out, v)` appends to `out` (`docs/design/language/12-builtins-and-stdlib.md`);
past a limited array's `.cap` that is a `Check::capacity`
(`docs/design/language/09.3-runtime-checks.md`). `honki run` of

```honk
fn f(m: u8[..4]&) -> i64 { format(m, "xyzwv"); return m.len; }
// called with m holding one byte
```

prints 6 (`honkc run` stops with "limited array capacity exceeded"), and
`honki check` accepts the same `format` in a `verified(abortfree)`
function. Fix: `honki/run/` performs the check; the abortfree judgment
(`honki/check/abortfree.honk`) judges `format`'s capacity; a case each.
