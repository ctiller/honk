# honki does not root a method call's result at its receiver

`honki/check/retroots.honk`'s `call_roots` never roots a method call's
result at its receiver: where the callee's returns give the receiver, the
result is rooted at the written arguments instead, as `root` did before
return summaries. So honki accepts, where language §9.2 (Store) and honk0
and honkc reject (at 4:15):

```honk
fn view(m: u8[>..]&) -> const u8[:] { return m[..]; }
fn walk(kept: (const u8[:])[>..]&) {
    var mine: u8[>..] = "abc";
    kept.push(mine.view());
}
```

Fix: give a method call's receiver as parameter 0's argument when rooting
its result; a root struct's component (`tests/stdlib/stdlib_slice_pool.honk`
reads `pool.items`) needs rooting at the component, not the whole receiver.
