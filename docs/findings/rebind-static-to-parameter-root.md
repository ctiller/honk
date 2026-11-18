# Whether a static-bound slice variable may be rebound to a parameter's root

`docs/design/language/09.2-roots-and-depth-check.md` (Rebinding) permits
rebinding "only within the same root or to a root at the same scope
depth", static data being the outermost scope, and gives parameters "roots
from each call site". Whether a variable bound to static data may then be
rebound to a view a parameter gives is not settled:

```honk
fn last(xs: const (const u8[:])[>..]&) -> const u8[:] {
    var r: const u8[:] = "s"; for x in xs { r = x; } return r;
}
```

honki and honk0 accept the rebinding `r = x` (honki rejects static data
rebound to a local's view, `s = mine[1..]` after `var s: const u8[:] =
"x"`). No case rests on it; `tests/errors_tc/holder_element_result.honk`
stores the view into an element instead, which §9.2 Store settles.

Options: (a) a parameter's root counts as the same depth as static data
for rebinding (the caller then judges what `last(arr)` gives, §9.2
Return); (b) it is the call site's root, deeper than static data, and `r =
x` is rejected where it is written.
