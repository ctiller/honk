# honki judges no depth rebinding of an optional, from a nested function, or between parameters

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

Parameters "inherit roots from each call site" (§9.2), and honki also
accepts `fn keep(h: H[>..]&, a: N&, b: N&) { var r .= a; r .= b;
h.push(H { r: r }); }` called as `var x = N { v: 1 }; { var y = N { v:
42 }; keep(hs, x, y); }` in `main`, where `hs` outlives `y`; `honki run`
then reads `hs[0].r.v` after `y` ends and prints 42. honkc rejects at
the `.=`: "re-binding r with a reference rooted at a different scope
depth". `tests/errors_tc/spec_depth_rebind.honk` (`y` a callee's local)
pins the same miss and is listed in `tests/baseline/honki.txt`; no case
has `y` in an inner block of the caller.

Fix: apply the rule to an optional first bound to a place (a `null`
start aside, §9.2 loops), to a nested function's `.=` of a captured
reference variable, and to parameters at each call's roots; add the
first two and the inner-block caller as cases.
