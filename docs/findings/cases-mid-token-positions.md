# Two rejection coordinates fall inside a token

`docs/rules/review.md` requires a rejection's position to land on the token
its message names. These declared columns land inside another token:

| Case | Declared | Lands in | Named token |
| --- | --- | --- | --- |
| `tests/errors_tc/checkfree_parallel.honk` | 14:75 | `dist` (starts 14:74) | the check `dist[w]`: `[` at 14:78, where `honki/check/` reports it |
| `tests/errors_tc/construct_grow_append_relative.honk` | 18:52 | `N<Graph>` of the second literal (`h`) | the call `bump<Graph>()`, 18:60 |

Fix: move each column to the token the message names (the bounds check's
`[`, the call `bump`), keeping programs and messages.
