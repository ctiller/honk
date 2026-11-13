# honki's quantifier check

`honki` refuses `runtime_check` on a quantifier only inside operators, not
under `if` or in an `assert` (targets §5.2).
