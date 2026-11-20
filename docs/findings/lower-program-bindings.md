# What `lower(p, target)` binds, and when (programs generic over capabilities)

`docs/design/05.3-compiled-code-and-lower.md` gives `lower(p, target)` as a
sketch: a backend `fn(p: const Program&) -> u8[:]` with a `requires` over
`p`, run at compile time after `p` is specialized "against the handlers in
scope and the target's platform capabilities". The owner chose the targets
HostC, X86, Aarch64 and SpirV (2026-11-19) and sketched (2026-11-20):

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

A GPU program's inputs bind at four times; the sketch places each:

| binding time | construct |
|---|---|
| lower time | value generics (`docs/findings/value-generics.md`) |
| per dispatch, a resource (buffer, uniform block) | a capability-instance generic `<B: Buffer>`, bound at `lower(quz<MyBuffer>, …)` |
| per dispatch, plain values | flat program parameters (push constants)? |
| per invocation (ids, varyings, outputs) | a target capability in the row? |

Points to settle:

* `docs/design/language/11.3-programs.md`: "A program is declared at top
  level, is non-generic and fully typed". Programs would be generic over
  capability instances (and value parameters); each instantiation is its
  own program.
* Lowering a program whose row names a capability no instance or handler
  binds (`bar`) is a compile error; the wording and position.
* What `MyBuffer` is: a named handler (`handler MyBuffer(var data: …) for
  Buffer`) whose parameters become the dispatch-time data (uniforms,
  storage buffers), or an instance installed by a `with` around `lower`.
* A `Buffer` capability's shape: a pool-like member over flat elements
  (`fn data() -> T[..]&`)? Its storage lives outside the program's stacks,
  which is why it escapes §11.3's flat-parameter rule.
* On HostC/X86/Aarch64, what `quz<MyBuffer>` means for `p.build(…)` and
  `h.run()`: does `build` take `MyBuffer`'s parameters?
* Per-invocation inputs (invocation ids, vertex attributes, fragment
  inputs and outputs): a target capability (`Gpu::invocation_id()`) or
  another form.
* Descriptor set/binding numbers for SpirV: from the generic's position, or
  written.
* Still open from the lower() question round (L1–L10): the `Program` type,
  how a backend runs at compile time, which rewrite passes run, math
  functions as builtins, the SpirV subset, and how `lower` is tested.

No implementation of `lower`'s surface follows until spec text exists;
honk's own backend under `honkc/be` is internal and proceeds. Related:
`docs/findings/value-generics.md`.
