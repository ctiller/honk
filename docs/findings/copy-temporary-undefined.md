# Which operands of `copy` are temporaries is undefined

`docs/design/language/04.2-construction-contexts.md` says "Copying a
temporary expression is an error" without saying which expressions are
temporaries; `docs/design/language/04.1-values-and-passing.md` lists
rvalues (a literal, a call's result, a constructing expression).
`honki/check/decls.honk` (`fresh_temp`) rejects only a non-reference call,
an array literal and a struct literal.

Evidence: `let b = copy(a + 1);` (with `let a = 2;`) is accepted by honki
built from this change and rejected by `honk0` ("copy of a temporary: the
value is fresh already"); `copy(mk().a)` for `fn mk() -> S` and
`copy("abc")` are accepted by honki.

Options: (a) every rvalue of §4.1 is a temporary for `copy`; (b) only a
call result and a constructing expression are, and §4.2 says so.
