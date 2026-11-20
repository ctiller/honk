# Remaining `const append` edge cases in `honki`

`docs/design/language/09.5-writability.md` (§9.5), `09.6-borrow-rights.md`
(§9.6), and `09.7-inferred-and-declared-rights.md` (§9.7) govern `const append`
interaction with transitive `const`, inferred callees, and reference slots.

Three localized edge cases remain in `honki`:

1. **Transitive `const` on value struct (`honki/check/array.honk:168`):**
   `struct S { r: const append i64[>..]& } fn bad(s: const S) { s.r.push(1); }`
   is accepted (`honki check` exit 0) because `receiver_right` returns `3` for
   non-reference bindings, ignoring `cval`/`read_only_path`.
2. **Unannotated `T&` callee growing a `const append` argument (`honki/check/constness.honk`):**
   `fn g(a: i64[>..]&) { a.push(2); } fn ok(out: const append i64[>..]&) { g(out); }`
   is rejected (`cannot .push through a non-writable value, §9.5`) because
   `const append` sets `ro = true` and `judge_constness` rejects `.push`
   recorded as a write on `a`.
3. **Writable ref local bound to `const append` (`honki/check/stmt.honk`, `roslot.honk`):**
   `fn bad(out: const append i64[>..]&) { let p: i64[>..]& .= out; print(f"{p[0]}"); }`
   is accepted (`honki check` exit 0), violating §9.5 Slots / §9.7.

Fix: check `read_only_path`/`cval` in `receiver_right`, distinguish growth
methods from element writes in `constness.honk` for `const append` arguments,
reject `const append` in non-`const` annotated reference bindings, and add
acceptance cases for each.
