# honki reports root-struct relative reference as resizable

Language §3.9 (`docs/design/language/03.9-relative-references.md`) forbids
relative references to `root struct` pointees ("root struct references must be
plain references"), and `tests/errors_tc/root_struct_relative.honk` expects
that message at 12:1.

`honki/check/relref.honk` (`resizable`) currently classifies every `root
struct` as resizable and reports `"the pointee of a relative reference cannot
be resizable: S&<u32> (§3.9)"`. Update `honki/check/relref.honk` to check
`root struct` separately and report `"root struct references must be plain
references"`.
