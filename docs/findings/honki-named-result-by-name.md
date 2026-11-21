# The reference checker takes same-named different locals as one named result

`docs/design/language/06.6-defer.md` rule 3 forbids a defer naming a
local with guaranteed placement, which
`docs/design/language/07.3-returns-and-placement.md` denies when different
locals are returned. `honki/check/nrvo.honk` finds the named result by
name (`named_result`, `check_named_defers`, `same_name`) but the returned
locals by declaration (`returned_locals`), so it judges both:

```honk
fn pick(first: bool) -> i64[>..] {
    if first {
        var a: i64[>..] = [1];
        defer a[0] = 99;
        return a;
    } else {
        var a: i64[>..] = [2];
        return a;
    }
}
```

is rejected at the defer ("pick returns by name"), while the same shape
with `Cell[>..]` locals is rejected as a copy. Due: accepted,
`pick(true)[0]` printing `1`, `pick(false)[0]` `2`; likewise an outer `a`
tail beside an inner block's `return a`. Needs an `ok` case. Candidate
fix: find the named result by declaration.
