# Function-value rejection coordinates select the wrong tokens

These oracles point at whitespace or punctuation before the expression their
diagnostic describes. Function-value parameters use `<{F}>` as specified in
`docs/design/language/07.6-static-function-values.md`; the columns must account
for those braces.

Paths below are relative to `tests/`; all end in `.honk`.

| Case | Declared position | Selected text | Expression starts |
| --- | --- | --- | --- |
| `coverage/tcc_block_arity` | 13:30 | `{` | `F`, 13:32 |
| `coverage/tcc_block_implicit_it_two_args` | 13:31 | space | `F`, 13:32 |
| `coverage/tcc_resize_fill_block_self_relative` | 15:41 | `,` | `F`, 15:43 |
| `errors_tc/cycle_result_block_value` | 14:30 | `{` | `F`, 14:32 |
| `errors_tc/fnval_computed_in_generic` | 13:38 | `,` | `G`, 13:40 |
| `errors_tc/funval_result_reference_argument` | 17:20 | `{` | `set`, 17:22 |
| `errors_tc/funval_result_reference_field` | 14:35 | `:` | `F`, 14:37 |
| `errors_tc/funval_value_slice_return` | 14:32 | `{` | `F`, 14:34 |
| `errors_tc/if_value_function_value_copy` | 13:62 | `{` | `xs`, 13:64 |
| `errors_tc/overloaded_function_value_nomatch` | 14:34 | `{` | `F`, 14:36 |

For example, `fn apply<{F}>(n: i64) -> i64 { F(n) }` places the call at
column 32, while `tcc_block_arity` requires column 30. The source text, not
agreement between compilers, establishes the mismatch.

`docs/rules/review.md` requires a rejection coordinate to select the token
its message names. Review these targets and update the position oracles to
the expressions above; retain the invalid programs and their rejection
claims. Do not shift compiler locations onto unrelated preceding tokens
merely to match these columns.
