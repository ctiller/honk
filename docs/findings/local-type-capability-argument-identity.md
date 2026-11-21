# Whether a capability argument is part of a local type's identity

`docs/design/language/03.2-structs.md` ("Local declarations"): a local
struct or enum's identity consists of "its declaration, its own type
arguments, and all type and static-function arguments of every enclosing
function ... Other code-specialization context (§10.2)—... and capability
handlers—does not distinguish that identity".
`docs/design/03.7-capability-instances.md`: "A generic parameter bounded
by a capability (`G: Graph`) stands for a capability matching `Graph`
(such as a generic instantiation `Graph<Tag>`)".

A capability-bounded parameter's argument (`Emit<bool>`, `Emit<i64>`) is
neither a handler nor plainly a type, so for

```honk
capability Emit<T> { fn count() -> i64; }
fn pair<G: Emit, H: Emit>() / { G, H } {
    struct Box { value: i64 }
    Box { value: G::count() + H::count() }
}
```

whether `pair<Emit<bool>, Emit<i64>>()` and `pair<Emit<i64>, Emit<bool>>()`
return one `Box` type is not stated.

honk0 and honkc (branch r8-local) make a local struct or enum take on
every enclosing type and static-function parameter, but a
capability-bounded one only when the declaration's own types name it, as
before: taking it on always left an unbound `G` in the type's arguments,
since both specialize capability parameters away before type checking.
So above they treat the two results as one type. No case covers this.
honki (`honki/check/localtypes.honk`) also takes such a parameter only
when the declaration's field types name it, and does not define a
function whose result holds a local type taking one; the calls above it
does not define (`type arguments to this type`).

Options: (a) a capability argument distinguishes identity like a type
argument; (b) it does not, like a handler; (c) it does only when the
declaration names the parameter (what the compilers do now).
