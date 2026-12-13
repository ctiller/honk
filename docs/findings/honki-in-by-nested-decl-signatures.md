# Nested declaration signatures and contracts inside `by` blocks misparse `use(...)` as `usestmt`

`docs/design/language/14.1-statements-and-expressions.md` restricts `usestmt` (`use expr ;`) to statements of a `by` block (`elsewhere use is an identifier`), as `tests/syntax/use_identifier_outside_by_ok.honk` checks for nested bodies. In `honki/syntax/parse_fn.honk` and `honki/syntax/parse_decls.honk` (and likewise `crates/honk0/src/parser/fndecl.rs`, `crates/honk0/src/parser/proof_decl.rs`, `crates/honk0/src/parser/capability.rs`, `honkc/front/p0_fndecl.honk`, `honkc/front/p0_proof.honk`, and `honkc/front/p0_capability.honk`), `in_by` is cleared only around the `{ ... }` bodies of nested `fn`, `proof`, `capability`, and `handler` declarations, not around their parameter refinements, return types, or contracts.

Observed on `honki`, `honkc`, `honk0`, and `honkfmt`: inside a `by` block, `fn helper(x: i64) -> i64 requires { use(3, 4); x > 0 }; { return x; }` fails at `,` with `expected ')' in parenthesized expression, found ','`, whereas the same declaration outside `by` parses and typechecks.

Fix: clear `in_by` across the full nested `fn`, `capability`, and `handler` declaration, and across a nested `proof` declaration up to its own trailing `by`.
