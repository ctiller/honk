# The format hook's out right

`docs/design/language/03.7-strings.md` names the hook `fn format(out: append u8[>..]&, v: T)`, but
104 cases declare hooks as `out: u8[>..]&`, a write right that `docs/design/language/09.6-borrow-rights.md` says
cannot grow; `tests/coverage/tcb_format_hook_shape.honk` quotes the removed
text; `honki/check/expr.honk:307,314` accepts any `u8`-array reference. Fix: say
whether a write-right `out` is a hook or an error, and update the cases,
the quote and `honki`.
