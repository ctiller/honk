# honki does not root a method call's result at its receiver

`honki/check/retroots.honk`'s `call_roots` roots a method call's result
at its receiver only where the callee's returns give a root struct
component of storage the receiver gives (`q.alloc_ref(v)`). Where they
give the receiver itself, the result is rooted at the written arguments
instead, as `root` did before return summaries. So honki accepts, where
language §9.2 (Store) and honk0 and honkc reject (at 4:15):

```honk
fn view(m: u8[>..]&) -> const u8[:] { return m[..]; }
fn walk(kept: (const u8[:])[>..]&) {
    var mine: u8[>..] = "abc";
    kept.push(mine.view());
}
```

Fix: give a method call's receiver as parameter 0's argument when rooting
its result, with a reject case of this shape as its artifact.
