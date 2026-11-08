# Decided, not yet in the specification (3)

Each was answered with its ★ pick, except Q3, which keeps `0b` binary literals (and drops numeric suffixes and `_` separators). The specification does not yet say these; writing them in is a reviewed change.

## E. Borrows and lifetimes

- **Q54 Must a pool-member body be literally a parameter or an `owner.field`
  tail?** honk0 accepts `if flip { a } else { b }`, which is unsound.
  (a) The literal form. (b) Anything shown to return the same array. ★a

## F. Programs, stacks and storage

- **Q55 Frame size in §10.4's stack budget.** The per-target constant has no
  bound, so whether two million activations fit 4 GiB isn't portable.
  (a) Bound the constant, for example at a few words. (b) Cases may only use
  budgets that hold for any constant. ★a. The case cgn_program_stack_shapes
  depends on this.
- **Q56 `stack(n)` with a non-literal `n`.** It is ignored today.
  (a) Require a constant integer expression. (b) Allow a run-time value. ★a
- **Q57 `struct S { big: i64[20], me: S&<u8> }`.** `self`'s offset doesn't
  fit `u8`, and honk0 gives an internal error. (a) A compile error.
  (b) A run-time `Check::convert`. ★a
- **Q58 `struct G { me: G&<u16>?, xs: i64[>..] }`.** A relative reference to
  a resizable pointee: honk0 *crashes* with `me: null` and rejects
  `me: self`. (a) Reject the declaration. (b) Allow it with `null` only. ★a
- **Q59 `return … from` targeting a generic function.** It is rejected today
  as "unknown function", and §7.9 doesn't exclude generics. (a) Allow it.
  (b) Forbid it. ★a

## G. The C boundary

- **Q60 Reserved export symbols.** honk0 rejects `main` and the stale
  `goose_init`/`goose_exit`, but accepts `honk_init`, which collides.
  (a) Reserve `main`, `honk_init`, `honk_exit` and the runtime prefix (`gs_`),
  in §7.11. (b) Reserve none: a clash is a link error. ★a
- **Q61 Symbol spelling for `extern` and `export`.** Should the symbol be a C
  identifier that isn't a C keyword? (a) Yes, for both, with a leading `_`
  allowed. (b) Any string. ★a
- **Q62 One symbol exported twice, including two overloads under one name.**
  (a) Reject. (b) Mangle the overloads. ★a
- **Q63 `export fn f(s: u8[:]) -> u8[:]`, a writable slice result.**
  (a) Reject: only `const u8[:]` may be returned. (b) Expose it read-only. ★a
- **Q64 `s: i32[>..]&` on an export.** Is a reference covered by "resizable
  array parameters are prohibited"? (a) Yes, by value and by reference.
  (b) Only by value. ★a. The case tcc_export_builder_param depends on this.
- **Q65 `return … from` inside an export whose target is the export
  itself.** (a) Allow it: only a target outside the export would cross C
  frames. Reword §7.11. (b) Forbid it. ★a. The case
  tcc_export_nested_return_from depends on this.
- **Q66 `extern fn format(out: u8[>..]&, v: T&)` as a format hook.**
  (a) Extern functions may be hooks, under the ordinary writability rule
  (§9.5). (b) They may not. ★a
- **Q67 `embed_file(path)`.** What is the path base, are absolute paths
  allowed, and what argument is accepted? ★Relative to the source file's
  directory, absolute paths allowed, and any constant `u8[:]` expression.
- **Q68 `--header` with no `export fn`.** (a) Reject. (b) Emit an empty
  header. ★a

## H. checkfree and bounds checks

- **Q69 [big] What decides checkfree acceptance?** §10.5 lists discharges
  "at least", and says checkfree is judged "after optimization" without naming
  the optimizations. honk0's set depends on whether the source contains
  `// bce:`, and it discharges e.g. `xs[i >> 1]` under `i < xs.len`.
  (a) checkfree is judged before optimization, using exactly the §10.5 list;
  further check removal is an optimization only. (b) It is
  implementation-defined, and tests use only listed forms. ★a, so that
  honkc agrees.
- **Q70 Does a `0 <= i < a.len` guard cover `a[i][j]` (an element array) on
  an unchanged path?** (a) Yes. (b) No. ★a
---
Not questions: about 40 spec-decided honk0 bugs that these passes found. I'll
fix those, each with a spec-cited case. Examples:
- handler copies nested two deep fail;
- a block literal that returns, in a function with 0 or 2 results, reaches
  the wrong handler;
- self-`become` with these shapes overflows the stack (§7.12);
- `with Check { }` and similar incomplete handlers are accepted (§3.1);
- `copy()` of a resizable struct with a `u8[]` prefix fails;
- a second `honk_init` is a no-op (§7.11);
- `u32 in X.nope` is accepted;
- `program square(n: i64 = 3)` is accepted.
