# Rejection coordinates on the wrong token (blocks and others)

`docs/rules/review.md` requires a rejection's position to land on the token
its message names. These declared positions select another token. Paths are
under `tests/`; "honki" is where `honki/check/` reports it.

| Case | Declared | Token there | honki |
| --- | --- | --- | --- |
| `errors_tc/defer_block_return` | 15:39 | `=` of `==` | `return`, 15:45 |
| `errors_tc/dotassign_nonref_block` | 17:16 | block parameter `it` | `last .= it`, 17:22 |
| `errors_tc/funval_empty_array_branches` | 17:17 | block parameter `it` | the `if` value, 17:23 |
| `errors_tc/relative_block_branch_copy` | 15:26 | block parameter `it` | the `if` value, 15:32 |
| `errors_tc/branch_join_arrays_function_value` | 13:50 | `F` of the call | the `if`, 13:52 |
| `coverage/tce_global_init_overflow_reject` | 15:16 | `4` of `i64` | the initializer, 15:20 |
| `coverage/eff_index_borrowed_pool_excl_lend_reject` | 22:20 | space before `a` | `excl`, 22:16 |

The first four sit exactly `it => ` (6 columns) before the token inside a
block literal; the fifth is the 2-column `<{F}>` shift of
`docs/findings/cases-function-value-diagnostic-positions.md`. The other
`excl lend` cases (`rights_declared_excl_lend`, `rights_excl_lend_marker_extra`)
point at `excl`. Update these coordinates to the token the message names
(honki's column above, unless review picks another token); keep the
programs and messages.
