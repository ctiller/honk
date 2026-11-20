# honki judges a var reference by its state where the check runs

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
"Rebinding and loops": a loop body is checked under the state previous
iterations leave, "including rebindings by nested functions or
callbacks"; §7.8 cycles) and §3.9 (a pool-relative link points into its
pool). honki reads a `var` reference's root or pool where the store is
checked, so a rebinding that reaches it later is missed:

* a loop's back edge: `inpool_null_var_loop_rebind`,
  `loop_block_rebind_feedback`, `nested_fn_reused_block_loop`,
  `nested_fn_reused_init_block`, `inpool_null_nested_read_loop`,
  `inpool_null_nested_read_init` (which first meets
  `honki/check/globals.honk`'s initializer abstention),
  `rebind_root_identity` (as `honki-relative-loop-rebind-read.md`);
* a nested function or block checked once and not again where it is
  called after a rebinding: `inpool_null_nested_read`,
  `nested_fn_reused_pool_link`;
* a recursive cycle's later rounds: `inpool_null_nested_read_cycle`,
  `nested_fn_reused_cycle_member`, `cycle_outer_rebind_round`.

All are in `tests/errors_tc/`; `honki check` accepts each but
`cycle_outer_rebind_round` (rejected for another reason) and
`inpool_null_nested_read_init` (not defined). In
`honki/check/inpool.honk` (`pool_of`) a `var` reference's pool is "not
known" (-1), which is accepted.

Fix: carry each `var` reference's roots and pools as flow facts joined at
loop heads (to a fixpoint) and at calls of code that may rebind it, as
§3.8 does for narrowing, and judge each store against them.
