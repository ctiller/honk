# Whether a program function hides or overloads a builtin of its name

`docs/design/language/11.1-modules-and-globals.md` says the program's
declarations hide the prelude (built-ins included), yet that functions of
one name in a namespace are one overload set "whoever declares them" (a
program's `format` overloads the builtin). With a global
`fn sorry(n: i64) -> i64` declared, `honki check` rejects
`assert a.len > 0 by { sorry("x"); };` ("expected a value of type i64,
got const u8[:]": hidden), while `honkc check` accepts it as `sorry`
evidence (overloaded); both let a program `format` overload the builtin.
`honki/check/afevidence.honk` (`evidence_call`, `find_fn`) and
`tests/proofs/abortfree_by_name_ok.honk` take the hiding reading.

Options: (a) a program function hides a builtin of its name, `format`
excepted (say so); (b) it joins the builtin's overload set (then state the
signatures of `sorry` and `runtime_check`). A case for the chosen reading.
