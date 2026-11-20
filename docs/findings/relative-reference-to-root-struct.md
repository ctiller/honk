# Whether a relative reference may point to a root struct is unstated

`tests/errors_tc/root_struct_relative.honk` expects `struct Link { s:
S&<u32> }`, `S` a `root struct`, rejected at the declaration with "root
struct references must be plain references". No sentence says so:
`docs/design/language/03.9-relative-references.md` forbids only a
resizable pointee, `docs/design/language/01-core-concepts.md` gives root
structs a class of their own ("retain their class regardless of their
fields"), and §3.4 (`docs/design/language/03.4-placement-rules.md`) says
"References to root structs follow standard reference rules".

Evidence: `honki check` rejects at the case's 12:1 with "the pointee of a
relative reference cannot be resizable: S&<u32> (§3.9)", because
`honki/check/relref.honk` (`resizable`) counts every root struct as
resizable, which §1's classes do not.

Options: (a) §3.9 forbids a root struct pointee in its own words (the
case stands, and honki's message follows); (b) a root struct counts as
resizable for §3.9 (the case's message changes); (c) it is allowed (the
case becomes an ok case).
