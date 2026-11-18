# A case writes the ungrammatical type `const const u8[:][2]`

`tests/globals/const_for_struct_constants.honk:18` declares
`let NAMES: const const u8[:][2] = ["a", "b"];` and expects it to compile.
`docs/design/language/14-grammar.md` (§14) gives a type at most one
`right?` prefix before its base (`type := lifetime? right? "tracked"? (prim
| qname tyargs? | "(" type ")") postfix*`), so the second `const` is no
base type; `honki` reports `type expected, found 'const'` at 18:18.

The line reads as a mechanical rewrite of `const NAMES: const u8[:][2]`
when `const` declarations became `let` (3ae6a6d9).

Fix: write `let NAMES: const u8[:][2] = ["a", "b"];` (an array of read-only
slices; a `let` global is already read-only, §11.1).
