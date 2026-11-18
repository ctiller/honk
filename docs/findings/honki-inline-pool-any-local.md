# honki lets a pool-relative reference point into any local under an inline handler

`docs/design/language/03.9-relative-references.md` and
`docs/design/03.7-capability-instances.md`: a `T&<u32 in Graph.nodes>`
points into the pool `Graph.nodes` names. `into_pool` in
`honki/check/instances.honk` treats any local array as the pool when an
inline handler handles the capability, so `honki` accepts and runs
(printing `6`):

```honk
var loc: i32[>..] = [3, 4];
var other: i32[>..] = [5, 6];
with Pool { fn nodes() { loc } } {
    let r: i32&<u32 in Pool.nodes> = other[1];
    print(f"{r}");
}
```

Under a named handler the same store is rejected (`a relative reference
in Pool.nodes must point into Pool.nodes`). Fix: take a local as the pool
only when it is the one the inline handler's pool member returns.
