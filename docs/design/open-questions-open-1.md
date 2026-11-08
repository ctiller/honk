# Open questions (1)

Not yet answered. Each gives options and a recommended pick ★.

## Follow-ups to the coverage rulings

- **F1 (Q1 warnings).** A case without a `warnings` key: (a) warnings are not
  checked; (b) it expects none. A case with the key lists every warning, so a
  compiler's extra warnings fail it. ★a
- **F2 (Q3 hex/binary prefix case).** `0X1F` and `0B101`: (a) rejected, as
  rustc does (lowercase `0x`/`0b` only); (b) accepted, as C does. ★a
- **F3 (Q3 rows).** Removing the type postfix `T / C` leaves rows only on
  function types (`fn(...) -> T / { C }`) and declarations. Confirm. ★yes
- **F4 (Q7 local types).** A local struct, enum or type alias is (a) visible
  in its whole block (as a nested function is, §7.5), may be generic, and is
  never namespaced (`struct a::B` locally is an error); (b) visible only after
  its declaration. ★a
- **F5 (Q12 kinds).** One name for two different kinds of declaration in one
  scope (a struct and a global, a capability and a struct) is (a) an error,
  functions overloading only with functions; (b) allowed. ★a
- **F6 (Q12 locals).** `let x = 1; let x = 2;` in one block: (a) allowed,
  the second shadowing the first, as in Rust; (b) an error. ★a
- **F7 (Q15 nesting).** A `const for` binder named like an outer `const for`
  binder, and `fn inner<U>` inside `const for <U>`
  (tests/typing/const_for_bindings.honk:54, :56): (a) both errors, like Q15,
  so no type-level name shadows another, and that case is rewritten;
  (b) inner shadows outer, and Q15 alone (a binder reusing a function's
  generic) stays an error. ★a
- **F8 (Q22/Q23 literals).** `[K.Drop, K.Drop]` unannotated has type (a) the
  ADT `K` (b) the variant `K.Drop`. Array literals of mixed numeric widths
  join as branches do (Q23), and `u32` with `i32` is an error. ★a
- **F9 (Q28 aliases).** `const A` for `type A = u8[:]` is `const u8[:]`, as
  for a type parameter. ★yes
- **F10 (Q29 constants).** A constant expression for a global of non-scalar
  type is a literal, fill, struct or array literal of constant expressions;
  float arithmetic stays out of `const for` lists. ★yes
- **F11 (Q31 instances).** An omitted instance argument is (a) inferred from
  an argument or the expected type first, else the innermost installed
  instance of its bound; (b) always the innermost. ★a
- **F12 (Q38 plain initializers).** Which also count as plain: (a) field
  paths of names (`p.b`) and `as!` (which performs no Check), but not
  indexing (which can); (b) none of them. ★a
- **F13 (Q44 may refer into).** Five shapes remain unspecified (field
  projection, temporary roots, unknown root versus a fresh root, slot reads,
  read-back of stored references). (a) Record a design debt in §9.2 and
  specify them in a later round from honk0's evidence; (b) specify them now.
  ★a
- **F14 (Q59).** With several specializations of a generic `f` active,
  `return … from f` targets the innermost active invocation, whose
  specialization gives `R`. ★yes
- **F15 (Q60).** Also reserve the `hk_` prefix honk.h uses. ★yes
- **F16 (Q61).** An `extern fn` with no symbol string whose Honk name is a C
  keyword is an error. ★yes
- **F17 (Q66).** A format hook's `out` parameter is `append u8[>..]&`, as
  §7.10's builder rule requires of an extern that grows a builder. ★yes
- **F18 (Q69).** §10.5's "analysis leverages" facts (index types,
  monotonicity, total operations) are part of the exact checkfree list, so
  tests/optimizer/checkfree_bfs.honk's `q[qh]` stays checkfree. ★yes
- **F19 (Q36/Q26).** `break`, `continue`, and `return … from` in a default or
  an initializer are errors too; a pending `var a = []` allows `.len` before
  its first element, and any use needing `T` is an error. ★yes
- **F20 (from honk0, Q71).** `qput(p)` with `p: const i64[>..]&`, a
  reference to non-fixed storage, against §4.1's rvalue-or-copy rule
  (tests/threads/codegen_threads.honk relies on it): (a) allowed, queuing a
  copy of the pointee's value; (b) an error, write `qput(copy(p))`. ★a
- **F21 (from honk0, Q72).** Does §10.4 state a minimum data-stack
  reservation (a `u8[..5000000000]` program needs over 2 GB)? (a) No, it is
  implementation-defined, and a program exceeding it aborts with the
  capacity check; (b) state a minimum. ★a
- **F22 (from honk0, case doubt).** tests/typing/float_literal_lets.honk and
  errors_tc/float_let_literal_{written,nested} word "a writable reference to
  an adaptable `let` is an error" as conditional on an adapting use, where
  §6.3 is unconditional. Their outcomes stand: (a) reword their comments and
  messages to §6.3's unconditional rule; (b) leave them. ★a
- **F23 (from honk0, tool cases).** A tool case can't pin `--version`'s
  output, since `honkc` and `honk0` print their own names. (a) testing.md
  gains a `{tool}` substitution (the compiler's name) in `stdout` and
  `stderr`; (b) such cases compare `stderr`/`stdout` lines only loosely.
  ★a
- **F24 (from honk0's tools fixer).** Undecided spots it assumed:
  `build foo` with no file `foo` is a usage error (2), checked before reading;
  `--color always` may print uncolored output (color is not contract);
  `run` may JIT, so `HONK_CC` affects only `build`. ★ all three as assumed
- **F25 (rules, from the tool-case review).** `stderr`/`wrong_stderr` lines
  match anywhere in standard error, including the indented note and excerpt
  lines tools §7.2 makes non-contract, so a `wrong_stderr` can trip on a
  conforming compiler's excerpt. (a) testing.md: a `wrong_stderr` line is
  matched only against lines that do not begin with whitespace (§7.2's
  contract lines); `stderr` keeps matching anywhere; (b) leave it, and keep
  `wrong_stderr` lines specific enough. ★a
- **F26 (from honk0, QN1).** Generic aliases over plain type parameters:
  `struct PL<T> { a: T } type W<T> = PL<T>; let v: W<i64> = …` (honk0
  rejects it, "unknown type: T"; alias generics only work as instance or pool
  parameters today). (a) Allowed: `W<i64>` is `PL<i64>`, as §14's
  `typealias` and §3.2's transparent aliases suggest; (b) alias generics are
  only instance or pool parameters, stated in §3.2 and §14. ★a
- **F27 (from honk0, QN2).** Proof and declaration words as identifiers
  (`enum F { invariant, b }` is accepted today): `invariant`, `tracked`,
  `spec`, `proof`, `verified`, `pub`, `atomic`, `discharge`, `requires`,
  `ensures`, `decreases`, `assert`, `calc`, `reveal`, `hide`, and the like are
  (a) contextual, added to §14.1's list; (b) reserved. ★a
