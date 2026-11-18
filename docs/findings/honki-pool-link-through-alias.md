# honki lets a pool-relative reference point outside its pool through an alias

`docs/design/language/03.9-relative-references.md`: a `T&<u32 in pool>`
points into the pool's array, and
`tests/coverage/eff_relative_ref_borrowed_pool_other_reject.honk` rejects
a link into another array. `into_pool` in `honki/check/instances.honk`
follows no reference local, so `honki` accepts and prints `6` (an
element of `other`) for, with `handler Arena(nodes: append i32[>..]&)
for Pool`:

```honk
var loc: i32[>..] = [3, 4];
var other: i32[>..] = [5, 6];
with Arena(loc) {
    let o: i32[>..]& = other;
    let r: i32&<u32 in Pool.nodes> = o[1];
    print(f"{r}");
}
```

and likewise through `let e: i32& = other[1];` and under an inline
handler returning `loc`. `other[1]` written directly is rejected. Fix:
judge the link by the alias's roots, and add these as rejection cases.
