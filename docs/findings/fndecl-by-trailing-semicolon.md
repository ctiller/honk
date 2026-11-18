# The grammar has no `;` after `fn ... by { ... }`; honki and cases use one

`docs/design/language/14-grammar.md` §14 ends `fndecl` at
`"by" blockexpr` and has no empty `topdecl`, while `proofdecl` takes
`";"?`. `honki/syntax/parse_fn.honk` accepts an optional `;` after a
function's `by` block, and cases rely on it:
`tests/coverage/syn_decl_forms.honk` (`fn h(n: i64) -> i64 by { };`) and
`tests/proofs/demand_by_contract_undeclared_reject.honk`, whose oracle (a
typecheck rejection at 14:4) holds only under honki's reading: under
§14's, line 14 is a parse error at the `;`.

Fix: add `";"?` after `fndecl`'s `"by" blockexpr` forms in §14, as
`proofdecl` has (the reference and both compilers already accept it), or
drop the `;` from those cases.
