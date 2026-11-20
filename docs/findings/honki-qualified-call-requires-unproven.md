# honki's call `requires`, once qualified calls mark files for checking

With honkc marking a file that makes a qualified call of a function with a
`requires` (`tests/proofs/call_requires_other_namespace_reject.honk`),
`honkc build` of `honki/driver/main.honk` checks ~141 more honki files and
fails: 20 "failed to prove requires at call" errors shown, 361 call sites
`unverified` in `honkc obligations`. The `requires` are honki's own
(`honki/demand/ast.honk`, `honki/demand/lexer.honk`, `honki/demand/parser.honk`).

Spec: `docs/design/04-proofs-and-lean-kernel.md` (a call's `requires` is an
obligation; unproven, it needs `by { ... }`); `docs/design/04.2-proof-automation.md`
(the floor's facts include "the conditions of enclosing branches and loops").

The shown errors are of three kinds:
1. The fact is kept by other functions, not stated at the call (a stored name
   is a token index; an atomic's arity was checked; a file start lies in the
   text): honki.honk 98, 101, 106, 110, 185; load.honk 64, 132 (`hast::text`),
   298, 324, 334; driver/main.honk 60; driver/suite.honk 314; run/globals.honk 88, 90.
2. A loop invariant is needed: driver/suite.honk 65 (`end >= 4` after a `while`).
3. The floor covers it, honkc does not prove it: load.honk 132 (`hast::at` in
   `for k in 0..path.n`), load.honk 353, honki.honk 277, check/globals.honk 206.
   honkc proves `k < l.n` there when the callee has no reference parameter,
   not when it also takes `a: Ast&` (`fn at(a: Ast&, l: List, i: i64)
   requires 0 <= i && i < l.n` called as `at(a, path, k)`).

honk0 assumes every proof; honkc now rejects honki without `--admit`
(`honkc build --admit` builds it). honki is not edited.

Options: (a) honki states the facts (kinds 1, 2) and honkc's prover is fixed
(kind 3); (b) kinds 1 and 2 take `runtime_check()` or `sorry` evidence;
(c) narrow the qualified-call marking.
