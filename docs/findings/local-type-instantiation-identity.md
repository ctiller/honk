# Local nominal type identity across enclosing instantiations is unspecified

`docs/design/language/03.2-structs.md` makes structs and enums nominal and
permits local declarations to reference enclosing type parameters. It does
not say whether a local type's identity depends on the whole enclosing
function instantiation or only the type parameters its declaration captures.

```honk
import os;
fn make<T, U>(x: T, ignored: U) {
    struct Box { value: T }
    Box { value: x }
}
fn same<V>(a: V, b: V) -> bool { true }
program main() / { Stdio, Foreign } {
    print(f"{same(make(1, true), make(2, 3))}");
}
```

Both results capture `T = i64`; their enclosing instantiations differ in
`U`. If identity depends only on captured parameters, `same` accepts and
prints `true`. If the whole enclosing instantiation distinguishes local
nominal types, its two arguments cannot bind one `V` under
`docs/design/language/07.1-declarations-and-generics.md`.

At `39c3dadd`, honk0, honkc, and honki all reject the field's `T` at 3:25,
before this comparison. The existing
`docs/findings/honki-local-alias-enclosing-type-parameter.md` describes that
lookup defect. `tests/typing/local_type_enclosing_generic.honk` exercises
one instantiation and cannot distinguish these identity rules.

Specify which enclosing parameters contribute to local nominal identity,
then add a case comparing different enclosing instantiations. Transparent
aliases still follow the identity of their substituted target.
