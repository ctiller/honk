# When may a compiler omit the Check::stack call check?

`docs/design/language/09.3-runtime-checks.md` (Check::stack) lets a compiler
omit the check "wherever the `stack` operation in force is exactly that call"
(`native_stack_overflow_abort()`) and let the native stack's guard fault make
it. `docs/design/03.3-check-effect.md` (Check::stack "never optimised away"
but under a proven depth bound), `docs/design/language/07.8-recursion.md`
("otherwise the check stays") and `docs/design/05.3-compiled-code-and-lower.md`
allow omission only under a proven depth bound.

The two readings differ for an unhandled Check::stack with no depth bound.
honkc's architecture plan (honkc/ARCHITECTURE.md §5) relies on 09.3's licence
there; it applies nothing beyond 09.3's text until this is settled.
