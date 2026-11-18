# Relative-reference rejections have stale operand columns

The cases below, all in `tests/errors_tc/`, declare columns before the
reference expression responsible for rejection. For example,
`tests/errors_tc/inpool_string_byte.honk` selects whitespace at 21:20;
its reference `r` is at 21:24. These oracles violate the named-token
requirement in `docs/rules/review.md`.

| Case | Declared | Operand in source |
| --- | --- | --- |
| `cycle_outer_rebind_round.honk` | 28:41 | `v` 28:45 |
| `inpool_merged_null_other_pool.honk` | 19:45 | `m` 19:51 |
| `inpool_null_nested_read.honk` | 25:57 | `v` 25:63 |
| `inpool_null_nested_read_cycle.honk` | 28:49 | `v` 28:55 |
| `inpool_null_nested_read_init.honk` | 26:63 | `v` 26:69 |
| `inpool_null_nested_read_loop.honk` | 24:58 | `v` 24:66 |
| `inpool_null_var_loop_rebind.honk` | 21:44 | `v` 21:52 |
| `inpool_string_byte.honk` | 21:20 | `r` 21:24 |
| `loop_block_rebind_feedback.honk` | 29:48 | `v` 29:56 |
| `nested_fn_reused_block_loop.honk` | 31:40 | `v` 31:48 |
| `nested_fn_reused_cycle_member.honk` | 29:44 | `v` 29:52 |
| `nested_fn_reused_init_block.honk` | 24:58 | `v` 24:66 |
| `resize_fill_pool_self_nested.honk` | 20:58 | `self` 20:66 |

`honk0 test` reports the operand positions above. The source positions,
not agreement with that output, justify reviewing and correcting these
coordinate oracles while retaining the rejection claims and counterparts.
