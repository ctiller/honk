# Open questions (2)

Not yet answered. Each gives options and a recommended pick ★.

## Follow-ups to the coverage rulings

- **F28 (from honk0, QN15).** Where §6.3's "a writable reference to such a
  `let` is a compile error" lands, given §9.6's unmarked `&x` grants append
  (read when `const`): (a) the reference is read-only, as for a `const`, and
  the error is at a write through it or at binding it to a writable slot,
  so `let p = &d;` in tests/typing/float_literal_lets.honk stands (honk0 does
  this now); (b) `&k` itself is the error. ★a
- **F29 (rules, from honk0).** The runner ignores trailing newlines when
  comparing an ok case's `stdout`, and many cases rely on it (their blocks
  end with a blank line beyond what `print` writes); testing.md says
  "exactly" only for tool cases. (a) State in testing.md that an ok case's
  `stdout` compares with trailing newlines ignored; (b) compare exactly and
  fix every such case. ★a
Already decided, and only needing the cases updated (the fix goes with the
spec change): Q11's `tracked` parameter syntax in three cases, Q35's three
blocks that take an argument without naming `it`, Q38's
named_init_order calls, Q49's cycle_pool_swap reason, Q61's
extern_block_dump symbol, and Q67's embed_file_nonliteral comment.

## honk0's NQ1–NQ4

- **NQ1: what may follow `excl` in a lend?** `f(excl if c { &xs } else { &ys })`
  is rejected today. §14.1's `unary` grammar allows any operand, but §9.6
  only ever shows places. (a) The operand must be a place or a call
  returning `excl`; say so in §9.6. (b) Any expression of reference type. ★a
- **NQ2: is a parenthesized assignment target an lvalue?** `a, (b) = 1, 2;`
  is rejected. The grammar's `lvalue := postfixe` admits `(b)`, but §3.8's
  list of lvalues doesn't mention parentheses. (a) Parentheses are
  transparent. (b) Never parenthesized: tighten §14.1. ★b
- **NQ3: can an earlier global's initializer use a later global as a
  `const for` source?** `let G = block { … const for <C> in [K] … }; let K = 1.5;`
  is accepted. (a) Compile-time uses of a named constant resolve in
  dependency order, as §3.3 sizes do; widen §11.1's exception. (b) Only
  `.len` and `.cap` are excepted. ★a
- **NQ4: "returned by name" when a `return` and the function's tail hand back
  different locals.** Does §6.6 rule 3 (a `defer` may not name a result
  returned by name) apply? (a) No: two different locals mean there is no
  guaranteed NRVO (§7.3). (b) The one occupying the slot counts. ★a
- **NQ5: is a `let` in scope inside its own initializer?**
  `fn depth(x: i64) -> i64 { x + 10 }` and then `let depth = depth(1) + 1;`.
  §11.1 says resolution "proceeds lexically" but not where a binding's scope
  starts. honk0's type checker calls the function (prints 12); its effects
  lowering did not until today. (a) The scope starts after the initializer,
  as in Rust: the call reaches the function. (b) It starts at the name, so
  `depth(1)` is "depth is a variable, not a function". ★a
- **NQ6: does an uncalled nested function's body keep a view live?**
  `var a: i64[>..] = [1,2,3]; let s = a[0..1]; a.pop(); fn g() { print(f"{s.len}"); }`,
  with `g` never called. §5.1 counts a variable as live where it is named
  "(directly or via a called nested function)". (a) A nested function names
  its captures where it is declared, so reject (honk0 today). (b) Only calls
  count, so accept. ★b
- **NQ7: what type does a value construct with no exit path have?**
  `let x: i64 = block { return 3; }; x` (inside `fn f(n: i64) -> i64`). The
  spec types divergence only through generic results like `abort<T = ()>`.
  (a) It takes any destination type, so accept (honk0 today). (b) It is an
  error. ★a

## Typecheck

- **QN3: instance storage that views its own storage.**
  ```
  handler Own(var bs: u8[>..], var v: const u8[:]) for St {
      fn keep() { v = bs[..]; }
      fn show() { print(f"{v.len}"); }
      fn take() -> u8 { bs.pop() }  // excl member
  }
  with g = Own([1, 2], "x") { g::keep(); g::take(); g::show(); }
  ```
  honk0 rejects it at `bs.pop()`, even when `show()` is never called after
  `take()`. (a) The instance's storage is live for the whole region, and the
  error is at the shrink in the member body. (b) Judged per call: `g::take()`
  is rejected only if a later member call reads `v`. ★a
- **QN4: is effects §3.7's type-level `excl` plus index-type check made on an
  uninstantiated generic?**
  `fn use_it<G: Pool>(w: u32 in G.nodes)`, where `Pool` has
  `fn wipe() excl(nodes)` and nothing calls `use_it`, is accepted.
  (a) Reject at the declaration, since "the check is made at the type".
  (b) Only per instantiation. ★a
- **QN5: a unit-result cycle function without `->`.**
  `fn f(n: i64) { if n == 0 { return (); } return f(n - 1); }` is accepted.
  (a) Accept. (b) §7.8 needs `-> ()`. ★a
- **QN6: a tail call forwarding several results.**
  `fn g(n) -> i64[>..], i64 { …; g(n - 1) }` is rejected with "returning 1
  value(s)". (a) A tail call forwards its results like `return f()`.
  (b) Only `return f()` forwards. ★a
- **QN7: a checkfree block in a plain `fn`.**
  It is rejected even when the block has no checks. (a) A block counts as a
  callee that must be written in a checkfree function, and proofs §4.1
  should say so. (b) Judge the block's own checks. ★a (close to Q69)
- **QN8: a named result whose resizable tail is a variable-mode ADT, not an
  array.** `R { n: i64, e: E.. }`, with links in `E.Many { xs: N[>..] }`.
  (a) NRVO applies, since §3.9 says "resizable tail". (b) Only array tails
  qualify, as honk0 does. ★a
- **QN9: `return out` inside a block literal, toward §7.3's named result.**
  (a) It counts, so accept. (b) It needs `copy(out)`, as honk0 does. ★a
- **QN10: `from_bytes<T[>..]>` where T holds plain or pool-relative
  references, or `T[>..<]` with relative references.**
  (a) A compile error, from §12's "preventing unverified pointers".
  (b) Validation fails at run time. ★a
- **QN11: are unreached functions typechecked, including `const for`
  clones?** (a) Every declared function is checked, which the suite already
  assumes (`errors_tc/unreached_param_hazard.honk`). (b) Only reached ones.
  ★a. Under (a), honk0 has a bug: an unreached function whose body has
  `return … from` another function skips the whole check, so
  `fn unused(n: i64) -> i64 { let b: bool = 5; return n from other; }` is
  accepted.
- **QN12: `.==` on scalar lvalues.** `x .== y`, with `let x = 1`, is
  accepted. (a) Reject, since §3.8's operands are references.
  (b) An lvalue binds by reference. ★a
- **QN13: does the "unconditional `break`" exception cover §5.1's
  enclosing-loop bullet?** (a) Yes, accept, as honk0 does. (b) No. ★a
