# Cases that no longer observe their `Check` member

Ten cases name the `Check` member they perform but no longer observe it
(`overflow_checked_by_default`, `div_euclid_overflow_i16`/`_i32`,
`convert_checked_by_default`, `convert_wider_slot`, `nonneg_division_wrap`,
`folded_overflow_aborts`, `assert_statement_fails`, `narrow_negate_wider_slot`,
`for_end_global_names`). Fix: a handler reporting the operands.
