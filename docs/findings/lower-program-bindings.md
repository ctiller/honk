# Programs generic over capabilities, and lowering an unbound row

`docs/design/05.3-compiled-code-and-lower.md` sketches `lower(p, target)`.
The owner chose targets HostC, X86, Aarch64 and SpirV (2026-11-19) and
sketched (2026-11-20):

```honk
program bar() / { Buffer } {
  ...
}
lower(bar, ...); // error, unset buffer types

program quz<B: Buffer>() / {B} {
  ...
}
lower(quz<MyBuffer>, ...); // ok, program has MyBuffer as an argument for uniforms
```

Points to settle:

* `docs/design/language/11.3-programs.md`: "A program is declared at top
  level, is non-generic and fully typed". Programs become generic over
  capability instances (and value parameters,
  `docs/findings/value-generics.md`); each instantiation is a program.
* Lowering a program whose row names a capability nothing binds (`bar`)
  is a compile error: its wording and position.
* What `MyBuffer` is: a named handler (`handler MyBuffer(var data: …) for
  Buffer`) whose parameters become the dispatch-time data, or an instance
  a `with` around `lower` installs.
* A `Buffer` capability's shape: a pool-like member over flat elements?
  Its storage is outside the program's stacks, which is why it escapes
  §11.3's flat-parameter rule.
* On HostC, X86 and Aarch64, what `quz<MyBuffer>` means for `p.build(…)`
  and `h.run()`.

Related: `docs/findings/lower-binding-times.md`.
