# Whether an implementation must match its demand's signature is unstated

`docs/design/04.4-demands-and-evidence.md` §4.4 says implementation files
supply "concrete structs (which must include all demanded fields)" and
"`fn`/`spec fn` bodies", and that an implementation `fn` inherits its
demand's contracts, but not how an implementation is matched to its
demand, whether its result type, its parameters' types, or a demanded
field's type must equal the demand's, nor whether a concrete struct may
restate a demanded `spec` field (`docs/design/language/11.1-modules-and-globals.md`
§11.1 makes two fields of one name an error).

Evidence: `honki/check/demands.honk` pairs a demand only with a body of
its name and identical written signature, and an open struct only with a
concrete one declaring each demanded executable field with its written
type and no field named as a demanded `spec` field; a demand beside a
function of its name with another signature (`fn f(x: i64) -> i64;` and
`fn f(x: bool) -> i64 { 2 }`) or a generic body (`fn f<T>(x: T)` beside
`fn f(x: T);`, T a struct), a demanded field typed otherwise, or a
concrete struct restating a demanded `spec` field (`spec m: i64` demanded,
`m: i64` or `spec m: bool` declared) is reported as "does not define this
yet".

Options: (a) the implementation's signature (or field type) must equal
the demand's, else a compile error; (b) it must convert to it (a result
returned as the demand's, Liskov as for contracts); (c) a mismatch is an
overload or a distinct field and leaves the demand unimplemented. For a
restated `spec` field: (d) allowed at the demand's type, kept once;
(e) an error.
