# Verdicts the relmisc fixes change that no case pins

Each program needs an acceptance case under `tests/`.

Rejected:
1. `let x .= g(n); x = 5;` with `fn g(r: i64&) -> i64& { let c: const
   i64& = r; return c; }` declared after the caller: at the write,
   "cannot write through this reference: non-writable provenance".
   `docs/design/language/09.5-writability.md` (§9.5): return constness
   is read-only "if any return path is"; §7.1: declarations are
   order-independent.
2. `var held: (Cell&<u32>)[1] = [xs[0]];`, `xs: (Cell&<u32>)[:]`, outside
   a generic: at `xs[0]`, "must point within the same root". §3.9
   (`docs/design/language/03.9-relative-references.md`).
3. A block given to a function in its recursive cycle whose value is an
   `if` or `match` of interpolated literals: at the block's call, "calls
   into its recursive cycle". §3.7 (a fresh `u8[>..]`) and §7.8
   (`docs/design/language/07.8-recursion.md`).
Accepted (main rejects them):
4. `k(&s)` for `fn k(v: i64[:])`, `s` a slice variable. §3.8
   (`docs/design/language/03.8-references.md`): a reference behaves as
   its pointee in by-value argument passing; §4.1.
5. `hi.apply()` for `fn hi()` and `fn apply<{F}>() { F(); }`. §7.1
   (`docs/design/language/07.1-declarations-and-generics.md`): `x.f(a)`
   is `f(x, a)`.
