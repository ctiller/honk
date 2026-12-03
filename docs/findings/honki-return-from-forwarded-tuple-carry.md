# `honki` rejects forwarded multi-result calls in `return f(...) from target`

`honki/check/stmt.honk` passes single-expression `return f(...) from target` (`r.vals.n == 1`) to `carries_static` in `honki/check/carried_from.honk`, whose `carried_leaves` handles `TK.Ref`, `TK.Opt`, and `TK.Slice` results of `Call` nodes but returns `false` when the forwarded call's type is a multi-result tuple (`docs/design/language/07.1-declarations-and-generics.md`, `docs/design/language/07.9-return-from.md`).

Observed on `honki`: with `let G_CONST: const P = P { x: 1 };`, `fn get_opt_pair(p: const P&) -> const P?, i64 { return p, 5; }`, `fn helper() { return get_opt_pair(G_CONST) from outer_pair; }`, and `fn outer_pair() -> const P?, i64`, `honki check` rejects line 6 (`a long-distance return may only carry references to globals or static data`), whereas `return G_CONST, 5 from outer_pair;` and `honk0 check` accept it.

Fix: check each view-holding slot of a forwarded tuple call in `carried_leaves`.
