# honki roots a nested function's result only at its arguments

`honki/check/roots.honk`'s `root` gives a call's result the deepest root
of its arguments, and in a nested function `root` takes a captured
variable (`R_UPVAL`) as static data and `owner` as unnamed caller storage.
So a nested function returning a view of a local it captures gives its
call a result rooted at static data, and `honki` accepts each of these, where
language §9.2 (Return: a result's roots are those its returns give; Store)
and §7.5 reject them (honk0 rejects them):

```honk
fn walk() -> const u8[:] {
    var mine: u8[>..] = "abc";
    fn get() -> const u8[:] { return mine[..]; }
    return get();   // a view of mine, which dies with walk
}
```

and `kept.push(get())` into a caller's array, with `get` returning
`mine[..]`, `mine[0]` by reference, or a captured slice `s = mine[..]`.

Fix: give a call's result the roots its callee's returns give (§9.2
Merged values), mapped through the call's arguments and, for a captured
variable, to that variable where the call is; across a recursive cycle,
by §7.8's return-root fixpoint.
