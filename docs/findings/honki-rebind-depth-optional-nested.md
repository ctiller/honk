# honki judges no depth rebinding from a nested function

`honki/check/rebind.honk`'s `depth_rebind`
(`tests/errors_tc/rebind_local_depth.honk`) judges a `T&` variable
rebound in its own function. honki accepts the program below, where
language §9.2 Rebinding
(`docs/design/language/09.2-roots-and-depth-check.md`: a first
binding's root, moved only within it or to one at the same depth)
rejects it; `honki check` and `honki run` accept it:

```honk
var x = N { v: 1 };
{
    var y = N { v: 2 };
    var r: N& = y;
    fn g() { r .= x; }
    g();
}
```

The same rebinding written directly in the block (`r .= x;`) is
rejected at the `.=`. A rebinding between two parameters is judged at
each call; one forwarded through a caller's own parameters is
`honki-rebind-depth-forwarded-params.md`.

Fix: apply the rule to a nested function's `.=` of a captured reference
variable, with that program as a case.
