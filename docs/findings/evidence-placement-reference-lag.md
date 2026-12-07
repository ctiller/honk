# `honki` does not define every statement-evidence form yet

`docs/design/04.8-evidence-scope.md` and
`docs/design/language/14.1-statements-and-expressions.md` put statement
evidence after the `;`, reserve `by`, add the `⚠️`/`🎲` marks and
`discharge p;`, make a `by` on a block or covering nothing an error, and drop
block proofs and `return by`. `honki` parses all of these, and the acceptance
cases are migrated to them.

`honki` reports these forms as not implemented yet (`pending_form` in
`honki/check/types.honk`, recorded by `honki/syntax/parse_stmt.honk`):

- statement evidence on a declaration, assignment or expression statement;
- an evidence mark on an assignment target;
- `discharge p;`;
- `by` before a calc step's `;` or a loop contract's `;`.

It accepts without error a `by` on a block (`let x = { 1 } by { ... };`) and
one covering nothing that demands evidence (`let x = 1 by { ... };`), which
§4.8 makes errors.

Update `honki` to §4.8 for all of these, with acceptance cases for each.
