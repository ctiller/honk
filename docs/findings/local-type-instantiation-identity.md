# Local nominal identity omits unused enclosing arguments

`docs/design/language/03.2-structs.md` distinguishes a local struct or enum
by all enclosing generic type and function arguments, including unused ones.
Code-generation context from §10.2 does not distinguish its nominal identity.

`tests/errors_tc/local_struct_identity_different_reject.honk` returns a
local `Box` from `make<T, U>` with the same `T` but different `U`, then asks
one `same<V>` call to accept both. Both compilers accept; honki abstains,
claiming that the specification leaves identity open. Its same-argument
neighbor also abstains. That language decision is now settled.

The enum neighbor is also wrongly accepted by both compilers; honki reports
`unknown type: T` before comparing identities. The distinct static-function
arguments in `tests/errors_tc/local_function_argument_identity_different_reject.honk`
are wrongly accepted by all three implementations. Equal function arguments
are accepted correctly.

Include the complete enclosing generic argument tuple in nominal identity,
preserve identity across code-generation contexts, and remove the obsolete
abstention in `honki/check/localtypes.honk`. Local alias lookup has its own
finding, `docs/findings/honki-local-alias-enclosing-type-parameter.md`.
