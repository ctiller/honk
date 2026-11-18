# honki keeps no narrowing past a block whose guard's else completes

`docs/design/language/06.4-control-expressions.md` §6.4 makes
`{ s1; guard c else { s3 } s2 }` the same as `{ s1; if c { s2 } else { s3 } }`,
and the state past a block the confluence of its exits. With

```honk
fn f(o: i64?) -> i64 {
    block { guard o == null else { print("x"); } return 0; }
    return o + 1;
}
```

the only exit reaching `return o + 1` is the else's end, where
`o != null`. `honki` (`honki/check/stmt.honk` `check_block`, `gother`)
rejects `o + 1` with "operator + cannot be applied to i64? and i64", for
`block { ... }` and a bare `{ ... }` alike, yet accepts the `if`/`else`
form it is equal to (`block { if o == null { return 0; } else { print("x"); } }`),
printing `x` then `0 5` for `f(null)`, `f(4)`; honk0 and honkc accept both.

Fix: past a guard whose else completes, keep what holds at the else's end
with the condition false, as the `if`/`else` join does; add an ok case.
