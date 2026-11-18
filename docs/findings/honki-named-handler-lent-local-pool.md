# honki does not take a local lent to a named handler as its pool

`docs/design/03.7-capability-instances.md`: a pool member returns "a
parameter the handler owns or borrows", and an inline handler captures
locals "as a named handler's parameters are lent".
`tests/effects/pool_inline_own_local.honk` accepts a link into the local
an inline handler returns, but `honki` (`into_pool` in
`honki/check/instances.honk`) rejects the named-handler equivalent at
`loc[1]` (`must point into Pool.nodes`):

```honk
handler Arena(nodes: append i32[>..]&) for Pool { fn nodes() { nodes } }
...
var loc: i32[>..] = [3, 4];
with Arena(loc) {
    let r: i32&<u32 in Pool.nodes> = loc[1];
    print(f"{r}");
}
```

An append lend may alias its owner (`docs/design/language/09.6-borrow-rights.md`).
Options: the lent local is the pool, as an inline capture is (an ok case
printing `4`); or neither is, and §3.7 says so.
