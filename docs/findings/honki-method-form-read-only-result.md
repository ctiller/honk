# honki accepts a write through a read-only result reached by method-call form

With `fn h(s: S&) -> S& { let c: const S& = s; return c; }` declared first,
`let x .= s.h(); x.v = 5;` passes `honki check` and `honki run` prints 5,
while the free-call form `let x .= h(s); x.v = 5;` is rejected. Language
§9.5 (`docs/design/language/09.5-writability.md`: a result is read-only "if
any return path is") and §7.1 (`x.f(a)` is `f(x, a)`) reject both. Related:
`docs/findings/honki-read-only-result-needs-cases.md`.

Fix: judge a method-call result's constness as the free call's; add a
reject case.
