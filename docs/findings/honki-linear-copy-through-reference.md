# `honki` mishandles linear moves and rejections through reference expressions

Language §4.1 (`docs/design/language/04.1-values-and-passing.md`) and §9.8
(`docs/design/language/09.8-linear-resources.md`) specify that at a by-value
linear destination, only naming an immutable local alias (`let alias = &a` /
`let alias .= a` of an owned variable or struct-field path in the owning
context) moves its target (whole or disjoint field moves), and every other
reference expression (`&a` at a value-typed destination, `{ &a }`,
`if`/`match`/`block`/`loop`, `var` references, container reads, or call
results like `pick(a)`) is a compile error.

Currently `honki` accepts `{ &t }`, `if true { &t } else { &t }`, and
`pick(t)` in `honki check` (duplicating or going stuck in `honki run`), accepts
`let s: Ticket = alias;` after `u = a;` redirects `alias` (duplicating the
linear value at run time), and abstains (`exit=2`) on moving through a local
alias to a field (`let r = &p.a; let s: Ticket = r;`). Fix `honki` and add
acceptance cases under `tests/resources/`.
