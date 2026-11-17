# Cases that no longer observe their `Check` member

Ten cases under `tests/` (such as `tests/runtime/overflow_checked_by_default.honk`,
`div_euclid_overflow_i16`/`_i32`,
`convert_checked_by_default`, `convert_wider_slot`, `nonneg_division_wrap`,
`folded_overflow_aborts`, `assert_statement_fails`, `narrow_negate_wider_slot`,
`for_end_global_names`) name the `Check` member from `docs/design/03.3-check-effect.md`
that they perform, but no longer observe it. Fix: a handler reporting the operands.
