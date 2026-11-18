# The named-result reject cases disagree with §7.3

`docs/design/language/07.3-returns-and-placement.md` §7.3: "Returns of
independent values that do not access that local—such as `return []` or
`return f"none"`—may coexist with the named result", and "If different
local variables are returned across distinct branches, only one can
occupy the destination slot; others are copied on return". §3.9
(`docs/design/language/03.9-relative-references.md`) forbids copying a
value holding a self-relative reference.

* `tests/errors_tc/named_result_rvalue_return.honk` rejects `maybe`
  (returns `[]` and the local `a`, a `Cell[>..]` with self-relative links)
  because "a is built where the result goes only where every return of
  maybe gives it". By §7.3's second sentence `a` stays the named result
  and nothing is copied; its counterpart
  `tests/codegen/named_result_rvalues.honk` accepts the same shape
  (`evens`). `honki check` exits 0. The case's oracle contradicts §7.3.
* `tests/errors_tc/named_result_two_locals.honk` returns `a` or `b`. One
  of them is copied, so a rejection follows from §3.9, but §7.3 does not
  say which one stays in place, so the declared position (20:23, the
  `return a`) is not settled. `honki check` exits 0
  (`honki/check/nrvo.honk`, `named_result`, gives -2 and nothing judges
  the copy).

Fix: drop or invert `named_result_rvalue_return` (an ok case). For
`named_result_two_locals`, options: §7.3 names which local occupies the
slot (and the case's position follows), or says neither is a named result
when two are returned (both copied; the error at the first return in
source order).
