# `honki` `call_terms` treats per-slot tuple summary terms as parameter indices

In `honki/check/retterms.honk`, `call_terms` iterates over `rs_terms_for(g, f)` without skipping per-slot tuple terms (`k >= RS_SLOT_BASE`). Any term with `k >= RS_SLOT_BASE` falls into the final `else` branch and passes its payload `x` to `call_arg(g, a, e, x)` as a parameter index. For `RS_SLOT_BASE + slot * 16 + RS_STATIC` (`x = 0`), this falsely records parameter 0 as a returned root of the calling function; for `RS_CAPT_*` payloads (`x >= nargs`), `call_arg` returns `-1` and sets `all = true`. Similarly, `call_gs` in `honki/check/retroots.honk` does not skip `kind >= RS_SLOT_BASE` and sets `other = true`.

Observed on `honki` vs `honk0`: with `fn ignore_arg(unused: const P&) -> const P?, i64 { return G_CONST, 9; }` and `fn wrap(p: const P&) -> const P?, i64 { return ignore_arg(p); }`, `return wrap(local_p) from outer;` exits 0 under `honk0 check` but fails under `honki check` (`a long-distance return may only carry references to globals or static data`), and likewise when `second_arg(a, b)` returns `b, 9` through `wrap2(local_a[..], "static")`.

Fix: skip `k >= RS_SLOT_BASE` in `call_terms` (`honki/check/retterms.honk`) and `kind >= RS_SLOT_BASE` in `call_gs` (`honki/check/retroots.honk`).
