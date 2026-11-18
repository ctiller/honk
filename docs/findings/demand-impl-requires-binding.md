# Which `requires` binds callers when an implementation states one

`docs/design/04.4-demands-and-evidence.md` §4.4: an implementation
inherits its demand's `requires`, and extra contracts "follow Liskov
refinement (weaker `requires` ...)". It does not say what an
implementation's own `requires` does: with `fn f(x: i64) -> i64;` and
`fn f(x: i64) -> i64 requires x > 0; { x }` the implementation's is
stronger than the demand's (none); with both stating one, which binds
callers is unsaid.

Evidence: `honki/check/demands.honk` (`attach_fn`) reports "does not
define this yet" for any implementation stating a `requires`, so
`f(-1)` and `f(5)` in `program main` are both not defined.

Options: (a) an implementation `requires` not implied by the demand's is
a compile error; (b) callers are bound by the demand's alone, the
implementation's an obligation on its body; (c) the implementation's
binds callers.
