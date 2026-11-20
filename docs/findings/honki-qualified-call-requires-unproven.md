# honki's call `requires`, once qualified calls mark files for checking

With honkc marking a file that makes a qualified call of a function with a
`requires` (`tests/proofs/call_requires_other_namespace_reject.honk`),
`honkc build` of `honki/driver/main.honk` checks ~141 more honki files and
fails with "failed to prove requires at call" (honkc shows the first 20).
The `requires` are honki's own (`honki/demand/ast.honk`,
`honki/demand/lexer.honk`, `honki/demand/parser.honk`).

Spec: `docs/design/04-proofs-and-lean-kernel.md` (a call's `requires` is an
obligation; unproven, it needs `by { ... }`); `docs/design/04.2-proof-automation.md`
(the floor's facts include "the conditions of enclosing branches and loops").

honkc's prover gaps at the sites first shown are closed (a loop's condition
across a call that also takes `a: Ast&`, nested fields, functions copied for
a handler). The 20 shown now are facts honki's own source does not state:
1. The fact is kept by other functions, not stated at the call (a stored name
   is a token index; an atomic's arity was checked; a file start lies in the
   text; a pool names two tokens): honki.honk 120, 123, 128, 132, 230;
   load.honk 72, 160, 395 (twice), 429, 441; driver/main.honk 91;
   driver/suite.honk 506; run/globals.honk 144, 149; check/optional.honk 349;
   check/relref.honk 544.
2. A loop invariant is needed: driver/suite.honk 77 (`end >= 4` after a
   `while`); check/optional.honk 343 (`t >= 0` past a binary search).
The last honkc miss (check/relref.honk 304, `i < names.n` in a `for` over
`0..names.n`) is closed: the automation's search now finds it.

honk0 assumes every proof; honkc rejects honki without `--admit`
(`honkc build --admit` builds it). honki is not edited.

Options: (a) honki states the facts (kinds 1, 2); (b) kinds 1 and 2 take
`runtime_check()` or `sorry` evidence; (c) narrow the qualified-call marking.
