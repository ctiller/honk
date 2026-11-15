# `const_unsigned_division` has no negative control

`tests/typing/const_unsigned_division.honk` is a success case with no
`wrong_stdout`, `wrong_stderr` or `wrong_exit`, which testing.md requires.
Fix: add a `wrong_stdout` whose first line is `0`, the result if
`A % (2^64-1)` were computed as the signed `i64.min % -1`.
