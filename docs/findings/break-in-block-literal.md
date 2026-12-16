# May `break` and `continue` in a block literal leave a loop of the caller's?

```honk
fn each<{F: fn(i64)}>() { for i in 0..3 { F(i); } }
for j in 0..3 { each() { x => if x == 1 { break; } } }
```

The block literal is written inside the `for j` loop and called from
`each`'s own loop. Two sentences bear on the `break`, and neither says
whether the `for j` loop encloses it:

* `docs/design/language/06.4-control-expressions.md` (§6.4): "Unlabeled
  `break` always binds to the innermost enclosing loop or `block`." It does
  not say whether a loop around a block literal encloses the literal's body.
* `docs/design/language/07.6-static-function-values.md` (§7.6, Lexical
  return): "A plain `return` statement inside a block literal is lexical: it
  returns from the **named function the block is written in**, not from the
  higher-order function executing the block, as a `break` or `return` inside
  a `for` loop does." Only `return` is called lexical; `break` appears in the
  comparison, and `continue` nowhere.

`honkc` and `honki` both reject such a `break` ("break outside of a loop or
block") and the same program with `continue` ("continue outside of a loop"),
as they do for a function body (`tests/coverage/tcf_break_outside_loop.honk`).
No test under `tests/` has a `break` or `continue` in a block literal that
leaves the literal.

Question: in a block literal, does a loop or `block` of the function the
literal is written in count as "enclosing" for `break` and `continue`
(§6.4), or is the literal's body like a function's, which none encloses?
