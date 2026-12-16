# Whether an `effect` member a defer performs is a function it calls

```honk
capability Tick { effect tick(); }
fn f() -> i64[>..<] {
    var xs: i64[>..<] = [3];
    with Tick { effect tick() { xs.push(1); unwind } } {
        defer Tick::tick();
        return xs;
    }
    return xs;
}
```

honki and honkc (`-O0`, x64) both accept this. The array `f` returns has 2
elements run by honki and 3 run by honkc. The same holds where the body runs
`abort("a")` under such an `Abort` handler, or fails an index check under such
a `Check` handler. Where the member ends in `resume`, honkc rejects the
`defer` and honki runs it.

What the text says:

- `docs/design/language/06.6-defer.md` (§6.6, Static restrictions) rule 3: "The
  body cannot name a local variable with guaranteed destination placement
  (§7.3), directly or through the functions it calls, transitively."
- `docs/design/03-effects-and-lowering.md` (effects §3.1): "a `fn` member is a
  call its handler answers, and an `effect` member is an operation whose
  handler takes control".
- `docs/design/language/09.3-runtime-checks.md` (§9.3): "Runtime safety checks
  are modeled as operations of the implicit `Check` capability".

Question: is the handler's `effect` member that an operation in the body runs
one of "the functions it calls"?
