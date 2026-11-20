# A parameter default's declaration-site effect context is unstated

`docs/design/language/07.1-declarations-and-generics.md` requires every
non-generic parameter default to be typechecked at its declaration, even
when no call omits the argument. The type obligation for a default that
calls is covered by `tests/errors_tc/param_default_call_mistyped_reject.honk`
and its valid neighbor `tests/typing/param_default_call_checked_ok.honk`.

The effect context for that declaration check is not stated. A default may
call a capability member although the function's own row does not name the
capability; the default runs at the caller when its argument is omitted.
For example, should `fn take(x: i64 = Value::get()) -> i64 { x }` be valid
when every caller supplies x, or handles Value when omitting x?

Specify whether declaration checking verifies only the default's type and
resolves its effects at omitted-argument call sites, or requires those
effects in the declared function's row. Add unused-default and handled-call
neighbors for that decision.
