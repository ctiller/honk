# Whether an implementation must match its demand's signature is unstated

`docs/design/04.4-demands-and-evidence.md` §4.4 says implementation files
supply "concrete structs (which must include all demanded fields)" and
"`fn`/`spec fn` bodies", and that an implementation `fn` inherits its
demand's contracts, but not how an implementation is matched to its
demand nor whether its result type, its parameters' types, or a demanded
field's type must equal the demand's.

Evidence: `honki/check/demands.honk` pairs a demand only with the body of
its written parameter types, and with `fn f(x: i64) -> i64;` and
`fn f(x: i64) -> bool { ... }` reports "does not define this yet"; it
still pairs `struct S { x: i64, .. }` with `struct S { x: bool }` by field
name alone.

Options: (a) the implementation's signature (or field type) must equal
the demand's, else a compile error; (b) it must convert to it (a result
returned as the demand's, Liskov as for contracts); (c) a mismatch is an
overload or a distinct field and leaves the demand unimplemented.
