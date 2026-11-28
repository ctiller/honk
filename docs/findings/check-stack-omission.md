# When may a compiler omit the Check::stack call check, and may the fault deliver it?

1. `docs/design/language/09.3-runtime-checks.md` (Check::stack) lets a
   compiler omit the check "wherever the `stack` operation in force is
   exactly that call" (`native_stack_overflow_abort()`) and let the native
   stack's guard fault make it. `docs/design/03.3-check-effect.md` ("omitted
   only under language §7.8's proven depth bound"),
   `docs/design/language/07.8-recursion.md` ("otherwise the check stays") and
   `docs/design/05.3-compiled-code-and-lower.md` allow omission only under a
   proven depth bound. The readings differ for an unhandled Check::stack with
   no depth bound.
2. Whether the `stack` operation in force is the default is dynamic: a
   `with Check` region anywhere up the stack, or the handlers around `run`
   (11.3), may handle it, and honkc compiles one body per function either
   way. Omitting the check therefore needs either a whole-program analysis or
   delivery of Check::stack at the guard fault itself (to a handler at the
   faulting point, outside any call into a cycle). 09.3 places the check
   "before the call"; fault delivery would move it.

Questions: which omission rule holds; and may Check::stack be raised at a
guard fault (and to which handler), or only at a cycle call.

**Craig, 2026-11-28:** "I think honk catching the stack overflow signal
should be enough for check invocation, at least in some constrained
detectable circumstances."

**Craig, 2026-11-28:** "If the check can be invoked via a guard page being
hit then that may be the implementation." So a guard fault that raises
Check::stack at the call boundary is the check, not an omission of it; the
09.3 / 03.3 / 07.8 omission wording is untouched by that design.
