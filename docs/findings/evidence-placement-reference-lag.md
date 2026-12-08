# `honki` and some cases predate statement evidence

`docs/design/04.8-evidence-scope.md` and
`docs/design/language/14.1-statements-and-expressions.md` put statement
evidence after the `;`, reserve `by`, add the `⚠️`/`🎲` marks and
`discharge p;`, make a `by` on a block or covering nothing an error, and drop
block proofs and `return by`. `honki` parses these.

`honki` reports as not implemented yet (`pending_form` in
`honki/check/types.honk`): statement evidence on a declaration, assignment or
expression statement; a mark on an assignment target; `discharge p;`; and
`by` before a calc step's or loop contract's `;`. It accepts a `by` on a
block or covering nothing, which §4.8 makes errors.

These cases still use such forms, so their claims need restating:

- a `by` on a block: `tests/proofs/spec_field_in_spec_code_ok.honk`,
  `tests/proofs/evidence_constructing_block.honk`,
  `tests/proofs/evidence_block_nonfixed_lvalue_reject.honk`,
  `tests/proofs/by_call_followed_parenthesized_expression.honk`,
  `tests/proofs/demand_codec.honk`;
- function evidence with no `ensures`: `tests/coverage/syn_decl_forms.honk`,
  `tests/optimizer/checkfree_bfs.honk`,
  `tests/proofs/function_by_body_reject.honk`,
  `tests/proofs/by_call_function_body_reject.honk`,
  `tests/proofs/function_by_call_requires_reject.honk`, and `get` in the
  first case above;
- a `by` on an expression raising no obligation (a struct literal, a
  tracked argument): `tests/coverage/syn_tracked_moves.honk`.

Update `honki` to §4.8 for all of these, and restate or remove each case,
with acceptance cases for each new form and rejection.
