# honki does not judge a read-only hole of `format(out, f"…")` against a writing hook

`docs/design/language/03.7-strings.md` (§3.7): `format(out, f"…")` appends
each part to `out`, an interpolated literal calling a type's hook for each
`{expr}`, and a hook taking `T` by reference receives the storage holding
`T` "(preserving writability, §9.5)". `tests/errors_tc/format_slice_ref_binder.honk`
rejects a by-value `for` binder printed through a `u8[:]&` hook that
re-points it.

`honki/check/call.honk` sends `format(out, f"…")` to the built-in
without rendering the literal, and nothing judges the holes' read-only
origins there. With that case's `B`, `H` and `format` hook and

```honk
var out: u8[>..] = [];
for s in arr { format(out, f"{s}"); } print(out);
```

(a probe with those declarations on lines 1-2 and the loop on line 8),
`honki run` prints `Q`; honk0 rejects at the hook's assignment (2:56,
"cannot write through this reference: non-writable provenance"). Main's
honki rejected it at the literal (8:32, "a mutable reference argument must
name storage"), a reason §3.7 does not give.

`docs/findings/honki-printed-literal-hooked.md` records the same gap for
`print(f"…")`, observed only once its literal is skipped.

Fix: judge each hole of an interpolated literal against the hook that
renders it, for `format(out, f"…")` as for `print(f"…")`.
