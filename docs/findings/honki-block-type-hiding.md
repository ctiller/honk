# honki does not let a block's type hide one outside its block

`docs/design/language/11.1-modules-and-globals.md` §11.1 puts a block's
`struct`, `enum` and `type` declarations in the block's scope, which hides
the scopes around it; only two declarations of one name in one scope are
an error. `honki/check/decls.honk` keeps a block's types beside the
namespace's in one table, so `taken` finds a block's `struct S` beside a
top-level `struct S` (or a global `S`, or a `struct S` in another
function's block) and honki reports "does not define this yet". Before,
it rejected each with "type name already declared".

This also blocks a case for proofs §4.4: a block's `struct S` beside a
top-level open `struct S { x: i64, .. }` completes nothing (the block's
struct is not the namespace's), but no case can check it while honki
abstains on the declaration.

Fix: resolve a type name to its innermost declaration, a block's types
scoped to the block, then add an ok case of a block's struct hiding a
top-level one and a reject case building the uncompleted open struct
beside a block's struct of its name.
