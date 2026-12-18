# Which program instance a literal-bound type argument builds

```honk
program show<T>(x: T, k: i64) -> i64 / { Stdio, Foreign } { print(f"{x}"); return k; }
let p = show.build(3, 4);
let q: Program<show<i64>> = show.build(3, 4);
let r = show<i64>.build(3, 4);
```

In `show.build(3, 4)` the literal `3` alone binds `T`.

What the text says, in `docs/design/language/07.7-generics-and-monomorphization.md`
(§7.7): "When a literal alone binds an unconstrained type variable, the
parameter becomes a **literal parameter** within the specialization: a
constant of unknown magnitude that adapts wherever it meets a concrete type."
`docs/design/language/11.3-programs.md` (§11.3): each concrete
instantiation `p<...>.build(args...)` forms "an independent program", and
the handle is a `Program<p<...>>`. Neither says which instantiation, and so
which handle type, a build whose type argument is a literal parameter makes:
whether `p` is the same program as `r` and of the type `q` declares.

honki reports "does not define this yet" for such a build.

Question: when a literal alone binds a generic program's type parameter in
`p.build(...)`, which instantiation `p<...>` is built, so that its handle is
or is not a `Program<show<i64>>`?
