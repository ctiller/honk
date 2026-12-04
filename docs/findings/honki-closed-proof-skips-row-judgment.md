# Closed `proof` declarations skip effect row checking in honki

`docs/design/04-proofs-and-lean-kernel.md` specifies that `proof` functions have an empty effect row and must reject calls to effectful operations.

In `honki/check/rows.honk`, `judge_rows` iterates over checked functions and guards the body check at line 411:

```honk
if f.f.has_row && f.f.body >= 0 {
    judge_fn(g, a, src, k, f.f, 0, g.norig);
}
```

Because `proof` functions have no declared `/ { ... }` effect row (`f.f.has_row == false`), `judge_rows` skips `judge_fn` on their bodies, leaving unhandled capability operations inside closed `proof` declarations undetected by `honki/check/rows.honk`.

Fix: run `judge_fn` in `judge_rows` for all functions with `f.f.body >= 0` (including closed `proof` declarations with empty effect rows).
