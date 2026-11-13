# The format hook's out right

Language §3.7 names the hook `fn format(out: append u8[>..]&, v: T)`, but
104 cases declare hooks as `out: u8[>..]&`, a write right that §9.6 says
cannot grow; `tests/coverage/tcb_format_hook_shape.honk` quotes the removed
text, and by its own reasoning its `wrong_stdout` becomes the right output;
`honki/check/expr.honk:307,314` accepts any `u8`-array reference. Fix: say
whether a write-right `out` is a hook or an error, and update the cases,
the quote and honki.
