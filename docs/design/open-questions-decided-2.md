# Decided, not yet in the specification (2)

Each was answered with its ★ pick, except Q3, which keeps `0b` binary literals (and drops numeric suffixes and `_` separators). The specification does not yet say these; writing them in is a reviewed change.

## D. Types and inference

- **Q24 Joining `u8 in g.items` with `u32 in g.items`.** (a) The widened
  index type. (b) A plain `u32`. ★a
- **Q25 `(18446744073709551615 & 1) + 4`.** (a) `u64`: the committed types
  unify (§6.1). (b) `i64`, re-defaulted by value, which is honk0 today. ★a
- **Q26 `var a = []; a.clear(); a.push(1);`.** (a) Reject `clear` before an
  element fixes `T`. (b) `clear`/`pop` leave `T` open. ★a
- **Q27 `var a = []; a.push("ab");`: is `T` `u8[]` or `const u8[:]`?**
  ★`u8[]`, an owned copy, and the spec should say so.
- **Q28 `const T` where `T` is bound to `u8[:]`.** Is `let s: const T = "hi"`
  fine? (a) `const` qualifies the first reference or slice of the binding,
  giving `const u8[:]`. (b) It applies only to postfixes written after `T`.
  ★a. The case eff_const_for_type_forms depends on this.
- **Q29 What `const for <X> in [E]` accepts.** Examples: `E: i64[2]`, and
  `1.5 as f32`. (a) Any named constant, plus cast literals, with the spec
  defining "compile-time constant". (b) Scalars and strings only, which is
  honk0 today. ★a
- **Q30 `let R .= B;` then `i64[R.len]`.** (a) Constant, 3. (b) Only
  non-reference globals count. ★a
- **Q31 An omitted instance type argument (`Link.Nil {}` inside a
  `with g = …`).** (a) The innermost installed instance, stated in the spec.
  (b) An error. ★a
- **Q32 `fn ap(f, x: i64) { f(x) }` with `ap(sq, 3)`.** (a) Reject: an
  untyped parameter is a type generic only. (b) Accept it, printing 9. ★a
- **Q33 A function-value generic used as a type (`y: F[] = []`).**
  (a) Reject at the declaration. (b) Reject at the call. ★a
- **Q34 `F(1) { it }`, a function value called with a trailing block.**
  (a) Reject. (b) Allow it when `F` is bound to a function that takes a
  block. ★a
- **Q35 [big] A block without `params =>`.** The spec mentions implicit `it`
  only in one comment. (a) No arguments if the block doesn't name `it`;
  exactly one, `it`, if it does; and two or more need a parameter list.
  (b) `it` is the first argument. (c) `it` is all of them. ★a, written into
  §7.6.
- **Q36 `return` where no function encloses it.** This covers a default
  argument (`a: i64 = if t { return 3; } …`) and a global initializer.
  (a) Reject both. (b) A default's `return` returns from the caller. ★a
- **Q37 `loop { if n > 3 { break; } break 5; }`, a bare `break` beside
  `break E`.** (a) Reject. (b) Accept it when the value is unused. ★a
- **Q38 Reordered named field initializers (§4.2 "proven free of side
  effects…").** How strong is the proof? (a) A stated syntactic rule:
  literals, names, `&lvalue`, non-trapping operators, and nested
  literals/branches of those, with no calls. (b) Transitive callee purity,
  which is honk0 today. ★a, so that honkc can match it.
- **Q39 `let a = 1 / 0;` in a body.** honk0 rejects it at compile time.
  (a) A run-time `Check::divide` (§6.2). (b) A compile error when both
  operands are constant. ★a
- **Q40 `let a: i64[..2] = [0; 3];`.** (a) A compile error when the overflow
  is statically known. (b) A run-time abort. ★a. The case
  tcf_fill_count_over_capacity depends on this.
- **Q41 `[..cap]` into a `T[..k]` destination.** (a) Only `T[..]`; write `[]`
  for `T[..k]`. (b) Allowed when `cap == k`. (c) Allowed when `cap <= k`. ★a
- **Q42 `null == null`.** It is accepted today and folds to `true`.
  (a) Reject. (b) Allow it. ★a
- **Q43 `for x, i in 3..6`, an index binder on a range.** (a) Reject.
  (b) Count from 0. ★a

## E. Borrows and lifetimes

- **Q44 [big] How precise is "may refer into" (§5.2, §9.6)?** honk0's root
  approximation has 104 uncovered lines, each deciding accept or reject for an
  unusual aliasing shape:
  - field projection;
  - temporary roots;
  - an unknown root as bottom, against a fresh root;
  - `depth >=` against `==`;
  - slot reads;
  - read-back of stored references.
  (a) Specify the analysis, at least "an unknown root may point anywhere at
  depth ≥ its root", since honkc must agree. (b) Leave it to implementations.
  ★a
- **Q45 `var s: i64[:] = b[0..2]; s = a[0..3];` across scope depths.** With a
  declared type, honk0 accepts it. With `var s = b[0..2]` it is rejected.
  (a) `=` on a slice variable is a rebinding either way, so both are
  rejected. (b) A declared type exempts it. ★a
- **Q46 A shrink of an initializer's own local:
  `let G = block { var a: i64[>..] = [1, 2]; a.pop(); a.len };`.** honk0
  rejects this, but accepts the same with `[>..<]`, or through a call.
  (a) Allow it. (b) Forbid local-declaring blocks in initializers. ★a
- **Q47 §5.1 emptied holders.** Does passing a top-level function as a value
  (`apply(1, noop)`) count as an intervening invocation? (a) Only an
  invocation that may store, meaning a nested function or block capturing the
  holder or array; reword §5.1. (b) Literally any function-value invocation
  intervenes. ★a
- **Q48 §7.8 "direct `return` operand" for a non-fixed recursive result.**
  Does it include `return loop { break f(n-1); }`, a tail `match` arm, and a
  tail `loop`/block break value? (a) Yes, any position whose value flows
  unchanged into the return slot. (b) Only a literal `return E`. ★a
- **Q49 A recursive call passing a reference rooted outside the pool its
  cycle's entry call used.** (a) Specialize again, within §7.8's bound of 16.
  (b) Reject. ★a
- **Q50 NRVO with several results:
  `fn f() -> (i64[>..], i64) { var out = []; …; defer print(out.len); return out, 2; }`.**
  (a) NRVO is per result position, so the defer is rejected (§6.6 rule 3).
  (b) There is no NRVO with several results, so it is accepted, which is
  honk0 today. ★a
- **Q51 Is §6.6 rule 3 (a defer may not name a result returned by name)
  transitive through callees?** honk0 applies it through direct calls.
  (a) Transitive. (b) Lexical. ★a
- **Q52 `var r: S&? = s; r = S{…};`: does a declaration's non-null
  initializer narrow the optional?** (a) No: only the listed forms and `.=`
  narrow. (b) Yes. ★a. The case tcf_write_through_optional depends on this.
- **Q53 [big] A tracked value at scope exit.** In
  `consume(tracked p: Permit) requires p.settled { return p.weight; }`, `p`
  is never moved. (a) Scope exit is allowed where `discharge requires P(it)`
  is proved (assumed under admit). A tracked type with no discharge clause
  must be moved. (b) Never; some explicit discharge form is needed. ★a, in
  proofs §4.1. Two coverage cases and a proofs case depend on this.
