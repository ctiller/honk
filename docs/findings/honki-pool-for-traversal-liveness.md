# honki misses an array of pool indices a for loop traverses across a nested with

`docs/design/03.7-capability-instances.md` makes installing a nested
handler for a capability an error while a value or borrow naming its outer
pool is live, and `docs/design/language/06.5-for.md` keeps a traversed
array live for the whole loop body. `honki/check/poolive.honk` does not
count that traversal, so `honki` accepts and runs, under `with Arena(a)`
(`handler Arena(nodes: append i32[>..]&) for Pool`):

```honk
var xs: (u32 in Pool.nodes)[>..] = [];
xs.push(2 as (u32 in Pool.nodes));
xs.push(1 as (u32 in Pool.nodes));
for x in xs {
    print(f"{Pool::nodes()[x]}");
    with Arena(b) { print(f"{Pool::nodes().len}"); }
}
```

`xs` is live at the inner `with`. Fix: count a `for`'s traversed operand
live through its body, and add the program as a rejection case beside
`tests/effects/pool_loop_live_reject.honk`.
