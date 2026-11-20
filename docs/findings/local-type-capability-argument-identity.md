# Whether a capability argument is part of a local type's identity

`docs/design/language/03.2-structs.md` ("Local declarations"): "A local
struct or enum's nominal identity consists of its declaration, its own
type arguments, and all type and static-function arguments of every
enclosing function, including unused and implicitly inferred arguments.
... Other code-specialization context (§10.2)—reference roots,
writability, borrow rights, destination/target stacks, request kinds, and
capability handlers—does not distinguish that identity".
`docs/design/03.7-capability-instances.md` ("Generic capability
parameters"): "A generic parameter bounded by a capability (`G: Graph`)
stands for a capability matching `Graph` (such as a generic instantiation
`Graph<Tag>`)".

The text names type arguments, static-function arguments, and capability
*handlers*. A capability-bounded generic parameter's argument is none of
these: it is a capability (`Emit<bool>`, `Emit<i64>`), not a handler and
not plainly a type. So for

```honk
capability Emit<T> { fn count() -> i64; }
fn pair<G: Emit, H: Emit>() / { G, H } {
    struct Box { value: i64 }
    Box { value: G::count() + H::count() }
}
```

whether `pair<Emit<bool>, Emit<i64>>()` and `pair<Emit<i64>, Emit<bool>>()`
return the same `Box` type is not stated.

honk0 and honkc (branch r8-local, commits implementing the §3.2 paragraph)
make a block-local struct or enum take on every enclosing type and
static-function parameter, but take on a capability-bounded parameter
only when the declaration's own types name it, as they did before. Taking
it on unconditionally left an unbound `G` in the local type's arguments,
because both compilers specialize capability parameters away before
type checking. So in the example above both compilers treat the two
results as one type (no case runs this; the example also hits
`docs/findings/local-type-same-name-other-block.md` if combined with
another local `Box`).

Options: (a) a capability argument distinguishes identity like a type
argument; (b) it does not, like a handler; (c) it distinguishes only when
the declaration names the parameter (what the compilers do now).
