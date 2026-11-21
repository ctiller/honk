# honki rejects a local enum naming an enclosing type parameter

`docs/design/language/03.2-structs.md` distinguishes a local struct or enum
by all enclosing generic type and function arguments, including unused ones.
Code-generation context from §10.2 does not distinguish its nominal identity.

`tests/errors_tc/local_enum_identity_different_reject.honk` returns a local
`enum Box { Value { value: T }, Empty }` from `make<T, U>` with the same `T`
but different `U`, then asks one `same<V>` call to accept both. honki
reports `unknown type: T` at the enum's payload before comparing
identities (`honki/check/localtypes.honk` makes block-local structs, not
enums, generic over their enclosing functions' parameters). Local alias
lookup has its own finding,
`docs/findings/honki-local-alias-enclosing-type-parameter.md`.
