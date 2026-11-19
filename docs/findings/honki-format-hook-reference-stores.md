# honki misjudges what a format hook taking its value by reference may store

Language §3.7 (`docs/design/language/03.7-strings.md`): a format overload
taking `T` by reference "receives the storage holding `T` (preserving
writability, §9.5); non-storage expressions are passed in a read-only
temporary". `honki check` on these `tests/errors_tc/` cases:

* `format_slice_ref_call_store`, `format_slice_ref_ref_store`,
  `format_slice_ref_var_store`: rejected at 16:56 ("cannot write through
  this reference: non-writable provenance") inside the hook `p = ...`,
  though the slice printed is a `var`'s, writable; the cases expect the
  hook's rebinding of that variable to a view of `g` judged at the
  rendering call (§9.2 rebinding depth).
* `format_literal_param_keep`: accepted; the hook keeps, through a
  handler, a reference to the temporary a literal parameter renders
  from.
* `format_rvalue_keep`: rejected at 22:22 ("expected a value of type
  i64, got const i64?", a narrowed optional field read); the case
  expects 17:56, the handler keeping the temporary an operator's result
  renders from.

Fix: give a hook's reference parameter the writability and root of the
storage an interpolated `{expr}` names (a temporary's for any other
expression), and carry its stores to the rendering call as a call's
store summary is carried.
