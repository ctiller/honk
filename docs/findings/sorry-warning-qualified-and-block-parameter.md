# The sorry warning misses `::sorry` and counts a block parameter named sorry

`docs/design/07.2-diagnostics.md` §7.2: "`check`, `build`, and `run` warn
once for each `sorry` (proofs §4.1) in the files whose obligations
`obligations` would list (§7.5), at the `sorry`, with the message
`sorry: ` and its reason, and ... end with `warning: <n> sorry`".
`docs/design/language/11.1-modules-and-globals.md` §11.1 makes `::sorry`
the builtin reached from the global namespace, and
`tests/proofs/checkfree_block_param_named_sorry_ok.honk` (language §7.6,
§11.1) says a block parameter named `sorry` is called by `sorry()`, which
is then no `sorry` evidence.

Both compilers decide the warning by the callee's spelling alone (honk0
`crates/honk0/src/cli.rs` `sorry_warnings`, honkc
`honkc/driver/stage_diag.honk`):

* `assert a.len > 0 by { ::sorry("qualified"); };` in an ordinary function
  checks with no warning and no `warning: 1 sorry`;
* `honk0 check` and `honkc check` on
  `tests/proofs/checkfree_block_param_named_sorry_ok.honk` print
  `14:22: warning: sorry: ` and `warning: 1 sorry` for the block
  parameter's call.

The evidence judgement under `verified(abortfree)` already treats both
cases as §11.1 and §7.6 say. No case checks the warning for either form.

Options: a case for each (expected stderr, or a tools case), and the
warning taking the evidence judgement's view of what a `sorry` is.
