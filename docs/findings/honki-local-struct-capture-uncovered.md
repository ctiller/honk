# A nested generic function loses a local struct's enclosing type binding

`honki/check/localtypes.honk` abstains on
`tests/typing/local_struct_nested_generic_ok.honk` at the `Box` parameter of
nested `get<U>`, saying no enclosing type binding is in force. `Box` names
`read<T>`'s local struct, whose field captures `T`; adding an independent
parameter `U` to the nested reader must not hide that binding under
`docs/design/language/03.2-structs.md` and
`docs/design/language/07.5-nested-functions.md`.

The nongeneric nested reader in
`tests/typing/local_struct_nested_parameter_ok.honk` passes. The new cases
also cover explicit local-type annotations, copies, array fields, literal
coercion, a local struct's own generic parameter, and mismatched fields.
Preserve the enclosing local type's environment when instantiating a nested
generic function. Cross-instantiation nominal identity remains separate in
`docs/findings/local-type-instantiation-identity.md`.
