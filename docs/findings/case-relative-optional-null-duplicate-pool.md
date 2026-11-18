# Optional relative-reference case redeclares `Pool`

`tests/codegen/relative_optional_null.honk` expects successful execution but
names both a capability (line 19) and a struct (line 38) `Pool` in the global
scope. `docs/design/language/11.1-modules-and-globals.md` §11.1 gives each
scope one name table and forbids duplicate declarations unless both are
functions. Both compilers reject the struct before reaching the null-offset
and self-link behavior the case claims to test.

Rename the self-link struct and its self reference and constructor, preserving
the capability and the output oracle, then review the corrected case. Allowing
a capability and struct to share the name would contradict §11.1.
