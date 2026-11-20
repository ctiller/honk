# honki rejects compound constant divisors when reordering struct literal fields

`docs/design/language/04.2-construction-contexts.md` (§4.2) and
`docs/design/language/06.2-integer-semantics.md` (§6.2) allow reordering a
struct literal field whose constant integer division has a provably nonzero,
non-overflowing divisor.

In `honki/check/fieldorder.honk`, `pure_int` only handles `IntLit` and unary
`-`, so compound constant divisors such as
`struct P { a: i64, b: i64 }; let p = P { b: 4 / (1 + 1), a: 5 };`
are rejected with `field initializers must follow declaration order`.

Fix: extend `pure_int` (or reuse overflow-safe, width-aware constant folding)
to evaluate parenthesized and binary constant integer expressions without
overflow, and add an acceptance case.
