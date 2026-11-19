# Missing-initializer oracle describes forbidden const declarations

`tests/errors/global_noinit.honk` rejects `let g: i64;` with the required
message `let and const global declarations require an initializer`.
The rejection is correct, but the diagnostic describes `const` as a global
declaration form.

`docs/design/language/11.1-modules-and-globals.md` defines globals as
constants declared with `let` or atomics declared with `atomic`;
`docs/design/language/14-grammar.md` permits those two introducers.
`tests/errors/const_decl_reject.honk` explicitly requires a parse rejection
for `const LIMIT: i64 = 10;`.

Fix: review changing the missing-initializer message to describe the valid
declaration, for example `let global declarations require an initializer`.
Retain its input, parse rejection, position and counterpart. Until that
oracle is corrected, improving the diagnostic alone makes the case fail.
