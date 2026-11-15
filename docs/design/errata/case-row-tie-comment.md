# `generic_capability_row_tie`'s comment

`tests/effects/generic_capability_row_tie.honk` says its second `f()` runs
where only `Emit<bool>` is installed; main's outer `with Emit<i64>` (count
5) is installed there too, and is what tells innermost from any handler.
