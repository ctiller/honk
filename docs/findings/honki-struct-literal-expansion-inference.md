# honki infers no struct type argument from a `const for` field expansion

`docs/design/language/06.5-for.md` (§6.5): "Fragments expand as separate
statement scopes, struct initializer fields, or `match` arms before
subsequent semantic checks." `tests/typing/const_for_bindings.honk`
(line 62) writes `Box { const for <C> in [17] { value: C, } }` for a
generic `Box<T>`, expecting T inferred as from `Box { value: 17 }`.

`honki check` reports "cannot infer generic parameter T of Box; use
Box<...> { }" at 62:15; with the field written (`Box { value: 17 }`) it
infers T. `honki/check/generic.honk` (`infer_struct_lit`) skips
initializers that are expansions (`fi.expansion >= 0`).

Fix: expand the fields (or unify each expanded field's value per binder)
before inferring the struct's type arguments.
