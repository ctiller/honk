# honki rejects a local enum's different instances at an argument

`docs/design/language/03.2-structs.md` distinguishes a local struct or enum
by all enclosing generic type and function arguments, including unused ones.

`tests/errors_tc/local_enum_identity_different_reject.honk` returns a local
`enum Box { Value { value: T }, Empty }` variant from `make<T, U>` with the
same `T` but different `U`, then asks one `same<V>` call to accept both.
honki rejects it at the second argument (`expected a value of type
Box.Value, got Box.Value`), not with the call's `no matching overload`
(`docs/design/language/07.7-generics-and-monomorphization.md`: "no matching
overload is for an argument that no T fits"): `unifies` in
`honki/check/overload.honk` matches a variant argument against a variant
parameter type of another instance of its enum.
