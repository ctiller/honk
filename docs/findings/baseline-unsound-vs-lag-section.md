# Baseline entries passed by another implementation placed under `## unsound` instead of `## lag`

`docs/rules/testing.md` ("Baselines") specifies that `## shared`, `## lag`, `## unsound`, and `## incomplete` divide a baseline and "every entry is in the first that fits: `shared` when every other implementation's baseline lists it (`honki` counts once `tests/baseline/honki.txt` exists); `lag` when another implementation passes it with every phase checked; `unsound` for a rejection case the implementation accepts; `incomplete` otherwise."

`tests/baseline/honki.txt` lists `tests/errors_tc/nested_fn_readback_later_local.honk` and `tests/globals/constant_alias_push_reject.honk` under `## unsound`, even though `honkc` and `honk0` pass both with every phase checked. Similarly, `tests/baseline/honk0.txt` lists `tests/errors_tc/instance_self_view_shrink.honk`, `tests/errors_tc/instance_view_shrink_no_call.honk`, and `tests/errors_tc/instance_view_shrink_uncalled.honk` under `## unsound`, though `honkc` and `honki` pass all three.

Fix: move those entries to `## lag` in `tests/baseline/honki.txt` and `tests/baseline/honk0.txt`.
