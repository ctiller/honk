# `var x;` is typed by its first assignment, not by usage-based unification

`docs/design/language/04.4-assignability.md` ("Mutability and definite
assignment"): "Unannotated locals (`let x = ...;`, `var x = ...;`,
`var x;`, `let x;`) infer their type via a usage-based **minimum-shape
unification** pass across their initializer, assignments, mutations, and
uses". `tests/typing/local_decl_infer_and_capture.honk` (`var x; x = 10;`)
and `tests/typing/local_decl_capture_valueless.honk` (`var<T> x; x = 42;`)
need only the first assignment.

honk0 (typecheck/flow_decl.rs, flow_assign.rs) and honkc
(tc/tc_flow_decl.honk, tc_flow_assign.honk) give `var x;` a placeholder
type that the first assignment checked replaces with the assigned value's
natural type (an integer literal's `i64`). Still uncovered: two branches
assigning different types first, and a use before any assignment in source
order. `let x;` takes the same path as `var x;`. A declaration's
`<'a>` lifetime capture (`var<'a> x`) is parsed and binds nothing: no
case names such a label after it.

`tests/typing/uninitialized_local_later_narrowing_ok.honk` now covers later
u8 uses of both an initially unassigned var and let. All three checkers
reject the first use as i64-to-u8 narrowing. The reference path is
`honki/check/pending.honk` (`undecl_decl`): first assignment still fixes
the type. Preserve usage constraints through assignment before committing
an unconstrained literal's default width.
