# honki judges no depth rebinding of an optional or from a nested function

`honki/check/rebind.honk`'s `depth_rebind`
(`tests/errors_tc/rebind_local_depth.honk`) judges a `T&` variable
rebound in its own function. honki accepts both programs below, where
language §9.2 Rebinding (a first binding's root, moved only within it or
to one at the same depth) rejects them; honk0 rejects each at the `.=`:

```honk
var x = N { v: 1 };
{
    var y = N { v: 2 };
    var r: N? = y;   // an optional first bound to y
    r .= x;
}
```

and the same with `var r: N& = y; fn g() { r .= x; } g();`.

Fix: apply the rule to an optional first bound to a place (a `null`
start aside, §9.2 loops) and to a nested function's `.=` of a captured
reference variable; add both as cases.
