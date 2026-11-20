# Verdicts and outputs of honki's root and relative-copy fixes no case pins

Each needs an acceptance case under `tests/`; `honki` now gives:

1. ok, was "copying a value ... which contains self-relative references"
   (main already accepts one given to `push`): an `if` of self-relative
   struct literals as an array literal's element or a `let`'s value
   (§4.3, `docs/design/language/04.3-in-place-construction.md`: the
   selected branch is built in place); `honki/check/relref.honk`
   `no_rel_copy`.
2. ok, was "returning a reference rooted in n": `fn f(ns: N[>..]&, keep:
   N&) -> N& { let n = ns[1].next; if n { return n; } return keep; }`
   with `struct N { v: i64, next: N&? }` (§3.8, §9.2,
   `docs/design/language/09.2-roots-and-depth-check.md`).
3. Output: with `struct S { val: Cell? }` and `s.val` null, `let r =
   &s.val; print(f"{r == null}")` prints `true` (was `false`), and
   `for &x in xs { if x { print(f"{x.v}"); } }` over `[c, null]`, `c.v`
   7, prints 7 (was 4) (§3.8,
   `docs/design/language/03.8-references.md`, §6.5).
