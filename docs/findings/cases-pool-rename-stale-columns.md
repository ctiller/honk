# Pool rejection columns predate the capability-named pools

Renaming instance pools (`g.nodes`, `g::m()`) to capability pools
(`Pool.nodes`, `Pool::m()`) lengthened these lines but kept their columns,
which now land before the token each message names:

| Case | Declared | Token there | Named token |
| --- | --- | --- | --- |
| `tests/coverage/tce_index_join_different_arrays.honk` | 28:35 | ` = z` | `z` 28:38 |
| `tests/errors/index_type_postfix.honk` | 15:28 | `des[` | `[` 15:31 |
| `tests/errors_tc/bound_type_to_index.honk` | 17:24 | ` = b` | `b` 17:27 |
| `tests/errors_tc/index_type_assign.honk` | 15:46 | `in` | `Pool` 15:49 |
| `tests/errors_tc/index_type_other_array.honk` | 19:29 | ` = w` | `w` 19:32 |
| `tests/errors_tc/inpool_self_elsewhere.honk` | 17:42 | `, next` | `self` 17:50 |
| `tests/errors_tc/resize_fill_pool_self.honk` | 18:36 | ` {` | `self` 18:44 |

`docs/rules/review.md` requires a rejection's column to land on the
token its message names; `honki` and `honkc` both report the named
token. Fix: move each column to the last column above, keeping messages.
