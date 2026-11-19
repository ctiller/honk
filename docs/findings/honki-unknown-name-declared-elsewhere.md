# An unknown name abstains when an unrelated declaration spells it

Language §11.1 (`docs/design/language/11.1-modules-and-globals.md`) resolves a
name through the scopes around its use. honki (`declared_anywhere`,
`honki/check/expr.honk`) instead reports an unknown name, or a type used
as a value, as "does not define this yet" (exit 2) when the name is
spelled as a declaration anywhere in the program, so an unrelated,
uncalled function changes the verdict (`honki/tools/metamorphic.py`,
transforms `shadow` and, with a parameter `k`, `cycle`):

- `tests/errors_tc/let_initializer_names_itself.honk` ("unknown
  identifier: k", exit 1) with `fn zz(k: i64) -> i64 { return k; }`
  appended: "unknown variable: k", exit 2.
- `tests/errors_tc/type_as_value.honk` ("S is a type, not a value") with
  `fn zz(S: i64) -> i64 { return 0; }` appended, or a `let S` or a nested
  `fn S` inside such a function: "unknown variable: S", exit 2.

The abstention is sound but gives up rejections §11.1 settles. Fix:
report the error when no declaration of the name is in scope at the use,
whatever other scopes declare.
