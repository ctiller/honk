# A function value passed as an explicit generic argument

`tests/errors_tc/member_funval_return_from_unassigned.honk` passes nested
function `helper` to `fn apply<{F: fn()}>()` as `apply<helper>()`. The
case tests definite assignment after a `return … from` reached through a
function value (§4.4, §7.9, effects §3.4), but honk0 and honkc stop at
the call: `23:44: unknown type: helper`. Both read every explicit generic
argument as a type (`apply<top>()` for a top-level `top` fails alike).
honki accepts it. No other case or design example writes a function name
in `<...>`.

Spec checked:

* `docs/design/language/07.6-static-function-values.md` §7.6: "A
  function-value parameter is written in braces in the generic parameter
  list" and "An argument to a function-value parameter must be a function
  name or an in-place block literal". Its examples pass functions as call
  arguments or blocks (`foo(1, h)`), never in `<...>`.
* `docs/design/language/07.1-declarations-and-generics.md` §7.1: "A name
  takes at most as many type arguments as its declaration has generic
  parameters". It speaks of type arguments only.

Neither says whether `apply<helper>()` binds `F` to `helper` or is an
error.

Options:

1. An explicit generic argument list may bind a function-value parameter
   to a function name, positionally; honk0 and honkc resolve a name there
   as a function when the parameter is `{F}`.
2. Function values are passed only as call arguments or blocks: the case
   is rewritten to `apply(helper)`, and `apply<helper>()` gets a reviewed
   rejection.
