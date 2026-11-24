# `honki` accepts recursive `excl` lend of `pp` beside live slice `s`

`tests/errors_tc/shrink_readback_param_recursive.honk` (language §5.2,
§9.6) tests a recursive call lending `excl pp` while a slice `s` into
`pp` is still used afterward. `honk0` and `honkc` reject it, while
`honki` currently accepts it (listed in `tests/baseline/honki.txt`).

Fix: judge recursive `excl` parameter lends against live slices in
`honki` and remove `tests/errors_tc/shrink_readback_param_recursive.honk`
from `tests/baseline/honki.txt`.
