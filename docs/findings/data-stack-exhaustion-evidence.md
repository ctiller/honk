# Can evidence exclude data-stack exhaustion?

`docs/design/04-proofs-and-lean-kernel.md` (§4.1) defines `abortfree` as no
run ending in an unhandled `Check` or `Abort`, with `Check::stack` removed
by a proven depth bound (`docs/design/language/07.8-recursion.md`).
`docs/design/language/09.3-runtime-checks.md` makes a guard-page hit (data
stack exhaustion) a process-wide trap that terminates "unconditionally",
outside `Check`. `docs/design/language/10-compilation-model.md` puts
variable-class locals and resizable frame-object elements on data stacks
(§10.3), and lets targets without address-space reservation use "checked
bounds" instead.

So a `verified(proven, abortfree)` function can still end its process by
exhausting a data stack, and a program that must never stop (a kernel)
has no property that says it will not.

Options:

1. A property (or part of `abortfree`) requiring a proven bound on each
   data stack's use, as §7.8's depth bound does for the native stack.
2. Exhaustion becomes a `Check` (say `Check::capacity`, as needing more
   than 2^48 bytes already is, §10.4), so `abortfree` and `proven` cover it.
3. Only on targets using §10.4's checked bounds, which then name the
   `Check` they fail.

Craig, 2026-12-14: option 2; exhaustion is a `Check` that `abortfree` and
`proven` cover and evidence may remove.
