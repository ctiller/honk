# A recursive default's non-fixed result escapes cycle checks

`docs/design/language/07.1-declarations-and-generics.md` treats a default
as its omitted argument under §7.8. A recursive call's non-fixed result
cannot land in that argument's temporary.

Honki accepts and runs `tests/errors_tc/cycle_result_in_default.honk`,
printing 1 (exit 0). An invented variant with `sink(s: u8[] = make(next()))`,
`make(k: i64) -> u8[]` calling `sink()`, and an atomic counter terminating
at zero also printed 1 (exit 0). Honk0 rejected that variant at `make` in
the default. Replacing the argument and result with `i64` made both run
and print 9, so the failure is the non-fixed temporary restriction.

Include omitted default expressions in the cycle and temporary analysis
in `honki/check/cycles.honk`, under the calling function's context.

`tests/errors_tc/cycle_generic_result_in_default_reject.honk` adds the
generic form, paired with `tests/typing/recursive_defaults_generic_fixed_ok.honk`.
The generic default must be judged under the same non-fixed-result rule.
