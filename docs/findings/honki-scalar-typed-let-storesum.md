# `honki` store summaries still inherit parameter roots for typed/derived scalar bindings

In `honki/check/storesum.honk` (`build_summaries`), `init_no_views` skips
recording parameter roots only for unannotated by-value bindings of simple
place/field/index expressions (`let x = p.d;`).

Explicitly-typed scalar bindings (`let x: i64 = p.d;`) and derived scalar
expressions (`let x = p.d + 1;`, `let x = copy(p.d);`) still inherit `p`'s
parameter mask in `g.salias` and are rejected when stored into a scalar field
of a longer-lived destination (`m[1].d = x;`).

Fix: extend `init_no_views` in `honki/check/storesum_mask.honk` to recognize
built-in scalar type annotations and scalar-valued expressions (arithmetic,
`copy(...)` of scalars) and add an acceptance case.
