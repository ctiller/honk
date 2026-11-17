# Named float expansion has an integer output oracle

`tests/typing/const_for_float_arithmetic.honk` expects `3` from formatting
the expansion of `let H = 1.5 * 2.0;`. The unannotated constant defaults to
`f64` in executable code (`docs/design/language/03.1-scalars.md` §3.1), and
`docs/design/language/03.7-strings.md` §3.7 requires positional float text
to include at least one digit after the decimal point. The oracle must be
`3.0`, as in `tests/coverage/tce_const_for_float_constants.honk`.

Both compilers currently reject the named arithmetic source; repairing
expansion exposes this separate oracle defect. Correct the expected text
and add the formatting specification link; retain the named arithmetic
source and its acceptance requirement.
