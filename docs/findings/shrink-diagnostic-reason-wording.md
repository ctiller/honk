# What a shrink's diagnostic says after "is still used" is not specified

`docs/design/language/05.1-grow-only-arrays.md` (§5.1) says when a shrink
is an error, and `docs/design/07.2-diagnostics.md` makes the first
error's message contract, but nothing defines the reason that follows
"while X is still used" or the verb `may shrink` against `shrinks`. Each
case below gets honki's verdict, line and holder, and expects other words:

| case (`tests/errors_tc/`) | expects | honki says |
|---|---|---|
| `shrink_holder_slot_field` | a reference to a slice that may point into it was stored there | a reference to what may hold a reference or slice into it was stored there |
| `shrink_holder_slot_store_through` | a reference to a slice that may point into it was stored there | a reference into it was stored there |
| `shrink_holder_contents_own_store` | a reference to a slice that may point into it was stored there | a reference into it was stored there |
| `shrink_param_contents_own_store` | the slices it views may point into it | it may hold a reference or slice into it |
| `slice_ref_store_elem_view` | it may hold a reference or slice into it | what it views may hold a reference or slice into it |
| `store_source_merged_copy` | a reference into it was stored there | a reference to what may hold a reference or slice into it was stored there |
| `shrink_readback_param_nested` | cannot call g: it may shrink pp | cannot call g: it shrinks pp |

`shrink_readback_param_recursive` also expects `may shrink pp`; honki
accepts it (a honki gap of its own: the recursive call's excl lend of
`pp` beside the live `s`).

Candidates: define the reasons (what the holder is, and how it reaches
the array) and when a call "may" shrink, in §5.1; or cut the oracles to
the part before the colon.
