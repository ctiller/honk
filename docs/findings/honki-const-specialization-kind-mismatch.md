# honki drops read-only specialization across slice and reference parameters

`docs/design/language/09.5-writability.md` specifies that calling a callee with any read-only (`const`) argument at a mutable reference or slice parameter specializes the call's `const` result status uniformly across both `T&` and `T[:]` parameters.

In `honki/check/roslot.honk` (lines 462-470), `ro_param_call` checks parameters matching target kind `k` (`TK.Ref` or `TK.Slice`):

```honk
let pk = if pt.k == TK.Opt { TK.Ref } else { pt.k };
if !((pt.k == TK.Slice || pt.k == TK.Ref || pt.k == TK.Opt) && pt.b == 0) || pk != k {
    continue;
}
```

Checking `pk != k` ignores read-only `TK.Slice` arguments when computing a `TK.Ref` return specialization and vice versa, missing cross-kind `const` result propagation (for example, a function taking `xs: u8[:]` and `x: i64&` returning `x`).

Fix: allow read-only specialization across all non-const `TK.Ref`, `TK.Opt`, and `TK.Slice` parameters (`pt.b == 0`) regardless of whether the return kind is `TK.Ref` or `TK.Slice`.
