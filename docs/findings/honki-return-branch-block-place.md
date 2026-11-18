# honki misses a returned branch block's own place under `return`

`honki/check/leafroot.honk`'s `block_value_escapes` reports a reference
result naming a place its branch's block owns only when the branch is
the body's tail (`tests/errors_tc/branch_root_reference_return.honk`).
Written with `return`, or with the place in a nested block, honki
accepts and runs it, where language §9.2 (Branch values, Return)
rejects it (honk0 rejects both at the place):

```honk
fn first(xs: i64[>..]&) -> i64& {
    return if xs.len > 0 { xs[0] } else { var t: i64[>..] = [4]; t[0] };
}
```

and `if c { xs[0] } else { var t: i64[>..] = [4]; { t[0] } }` as a
body's tail.

Fix: judge a returned value's branch blocks on every return path and
through nested blocks; add both as cases.
