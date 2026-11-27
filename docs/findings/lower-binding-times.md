# When a lowered GPU program's inputs bind

`docs/design/05.3-compiled-code-and-lower.md` specializes `p` "against the
handlers in scope and the target's platform capabilities" and says no more
about a GPU program's inputs. A shader's inputs bind at four times; the
owner's 2026-11-20 sketch (`docs/findings/lower-program-bindings.md`)
places the first two:

| binding time | construct |
|---|---|
| lower time | value generics (`docs/findings/value-generics.md`) |
| per dispatch, a resource (buffer, uniform block) | a capability-instance generic, `lower(quz<MyBuffer>, …)` |
| per dispatch, plain values | flat program parameters as push constants? |
| per invocation (ids, varyings, outputs) | a target capability in the row? |

Points to settle:

* Plain per-dispatch values: program parameters (push constants), or only
  through a handler's parameters.
* Per-invocation inputs and outputs: a target capability
  (`Gpu::invocation_id()`) or another form.
* SpirV descriptor set/binding numbers: from the generic's position, or
  written.
* Still open from the lower() question round, each a finding of its own:
  `docs/findings/lower-program-type.md`, `lower-backend-evaluation.md`,
  `lower-rewrite-passes.md`, `lower-math-builtins.md`,
  `lower-gpu-subset.md`, `lower-targets-and-outputs.md`,
  `lower-testing.md` and `lower-wgsl-target.md`.

No implementation of `lower`'s surface follows until spec text exists;
honk's own backend inside `honkc` is internal and proceeds.
