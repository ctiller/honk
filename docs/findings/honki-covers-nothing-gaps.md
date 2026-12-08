# `honki` accepts some evidence that covers nothing

`docs/design/04.8-evidence-scope.md` makes evidence that covers no
obligation a compile error. `honki` accepts and runs:

- `f(a) by runtime_check()` and `f(a)⚠️` where `f` has no `requires` and an
  unrefined parameter: `may_raise` in `honki/check/evscope.honk` treats every
  call as raising one;
- nested evidence such as `(a + 1 by runtime_check()) by runtime_check()`
  and `need((a by runtime_check()) by runtime_check())`, where the outer one
  covers nothing the inner did not;
- a mark on a block's or `if` branch's value bound to an unrefined
  destination, `let r = { n⚠️ };` and `let r = if c { n } else { n⚠️ };`:
  `dest_free` treats any block other than a function body as not free.

`honkc` accepts the call and block forms too.
`docs/findings/evidence-covers-nothing-spec-claims.md` covers only spec code.

Fix: judge a call by its callee's `requires` and parameter refinements, and a
block's value by its destination; add a rejection case for each form.
