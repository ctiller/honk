# honki accepts `old(e)` in a function body and its run is stuck

`docs/design/04-proofs-and-lean-kernel.md` §4.1 gives `old(e)` ("evaluates
`e` at entry") in `ensures` and in a function's proof block, and says
nothing of it elsewhere in a body. `honki/check/call.honk` accepts `old(e)`
anywhere in a function, laying out a slot that nothing fills at entry, so

```honk
fn mk() -> i64 { let q = 2; old(q) }
```

checks and its run ends "honki: stuck" (exit 3). In a global initializer
it is "unknown function: old" (`tests/errors_tc/old_global_initializer.honk`),
and in a function written in one honki does not define it.

Options: (a) `old` is a contract-only form, an error in a body; (b) it is
valid anywhere in a function and evaluates `e` at entry. The spec should
say which; honki then rejects or fills the slot at entry, with a case.
