# global_var_reject's message names a const global the grammar has not

`tests/globals/global_var_reject.honk` expects `var count = 0;` rejected
at parse with "a global is declared with let, const or atomic", but
`docs/design/language/14-grammar.md` (`globaldecl := ("let" | "atomic")
...`) and §11.1 ("a constant (`let`) or an atomic") allow no `const`
global, and `tests/errors/const_decl_reject.honk` rejects one. `honki`
(`honki/syntax/parse_top.honk`) reports, at the case's position, "a global
is declared with let or atomic, never var (§14)".

Fix: change the case's `message` to "a global is declared with let or
atomic" (or another part both say), or add `const` globals to §14 and
drop const_decl_reject.
