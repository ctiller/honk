# honki's verdict changes when a callee is declared after its caller

Language §11.1 (`docs/design/language/11.1-modules-and-globals.md`): "Top-level
declarations are order-independent". honki reads what a callee's body
implies at a call before checking that body when the callee comes later,
so moving one declaration to the end of its file flips the verdict
(`honki/tools/metamorphic.py`, transform `reorder`):

| Case | Moved last | Verdict |
|---|---|---|
| `tests/errors_tc/format_shrinks_rendered_passed.honk`, and `format_shrinks_later_arg_passed`, `_rendered_adt_held`, `_rendered_adt_forwarded` | `fn show` | reject to accept |
| `tests/errors_tc/slice_ref_readonly_slot_result.honk` | `fn get` | reject to accept |
| `tests/errors_tc/return_const_paths.honk` | `fn choose` | reject to accept |
| `tests/effects/pool_return_from_toplevel_reject.honk` | `fn g` | reject to accept |
| `tests/resources/array_empty_return_call_ok.honk` | `fn make` | accept to reject ("tracked value result of type Ticket is dropped without discharging") |

The wrong accepts are unsound; the wrong reject loses a valid program.
`return_const_paths` is `honki-const-return-check-order.md`'s defect.

Fix: judge each call against its callee's summary once every body has
been checked (as `honki/check/retroots.honk`'s rounds do for roots), or
abstain where the callee is not checked yet.
