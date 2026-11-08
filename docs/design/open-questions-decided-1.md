# Decided, not yet in the specification (1)

Each was answered with its ★ pick, except Q3, which keeps `0b` binary literals (and drops numeric suffixes and `_` separators). The specification does not yet say these; writing them in is a reviewed change.

## A. Conformance

- **Q1 [big] Are warnings part of conformance?** §6.3 (redundant casts),
  §6.1 (decided comparisons), and §3.8/§4.1 (redundant `&`) each say "emits a
  compile-time warning". honk0 computes warnings and never prints them, and
  the runner ignores `// warning:` comments, which leaves 58 lines unjudged.
  (a) Yes: the harness gets a `warnings:` expectation, and the compilers print
  them. (b) Advisory only: they are not tested. ★a
- **Q2 [big] Implementation limits.** The spec states none of these, and honk0
  has each one:
  - a checker depth of 501 nested compile-time calls. The release build
    *crashes* on a valid chain of 600 functions;
  - a `const for` expansion of at most N nodes;
  - 1024 data stacks;
  - a loop flow analysis that must settle within 16 passes;
  - an 8-round fixpoint.
  (a) A §10-style "implementation limits" list. Each limit gets a stated
  minimum and a compile error, and no input may crash the compiler. (b) No
  limits: the checks must be iterative and unbounded. ★a, plus "never crash"
  now.

## B. Grammar and lexical

- **Q3 [big] Is §14 exhaustive?** honk0 accepts all of these, and §2.2/§14 have
  none of them:
  - numeric suffixes (`5u8`, `1f32`), `0b101`, and digit separators `1_000`;
  - the namespace forms `namespace a::b;`/`a.b;`, `pub import x;`, and
    `import "x" as y;`, `import a.{b, c};`;
  - a row on a handler declaration, `handler H for C / { Stdio } {…}`, which
    is parsed and dropped;
  - `fn f() -> i64 / C`, `fn f<effect E>()`, `ensures |r: i64| …`,
    `{v: i64 where v > 0}`, and a trailing `..,` in a struct.
  (a) §14 is exhaustive: reject them all and delete the code. (b) Add some to
  the spec. ★a, deciding separately whether you want `0b` and `_` separators.
- **Q4 Raw line breaks in `"…"`, `f"…"`, `'…'`.** §2.2 is silent. honk0
  rejects them. (a) Reject, and say so: use `"""` for multi-line text.
  (b) Allow, with the newline in the text. ★a
- **Q5 `export extern fn f() -> i64;`.** §14's `fnqual*` allows both
  qualifiers. (a) Reject, and allow at most one in §14. (b) Allow, as a
  re-exported C symbol. ★a
- **Q6 `return by { }`.** Today `by { }` parses as a struct literal of a type
  named `by`. (a) A proof block on the return. (b) A struct literal. ★a
- **Q7 Local `struct`/`enum`/`type` in a body.** §14.1 `stmt` has none of
  them, yet the suite uses local structs. (a) Add them to §14.1, allowed only
  where they don't mention the enclosing type parameters, and with
  `tracked`/`root` prefixes. (b) Forbid them. ★a
- **Q8 `program main()` with no parameters.** §11.1 names
  `main(args: const u8[:][:])`, while §14 allows `params?`. (a) Allow zero
  parameters. (b) Require `args`. ★a
- **Q9 `var x; x = 1;`.** The grammar allows it, and §4.4 allows a `let`
  without an initializer. (a) Reject: an initializer-less declaration needs a
  type. (b) Infer the type from the first assignment. ★a
- **Q10 `let a, b: i64 = two();`.** The grammar allows it, and §7.1 shows only
  the unannotated form. (a) Reject, and tighten the grammar. (b) The
  annotation applies to every name. ★a
- **Q11 `tracked` in `param := "var"? "tracked"? ident`.** It has no meaning
  anywhere, and only dead continuation code uses it. (a) Drop it from the
  grammar. (b) Define it. ★a

## C. Declarations and names

- **Q12 [big] Duplicate declarations in one scope.** The spec never forbids
  them. honk0 rejects duplicate globals, handlers, parameters, fields and
  variants, but *accepts* two `capability C {…}`. (a) Reject every non-function
  duplicate, capabilities included, with one sentence in §11.1. (b) Allow
  some. ★a
- **Q13 Default values outside plain functions.**
  - Program 1: `capability C { fn m(x: i64 = 3) -> i64; }` with `C::m()`.
    honk0 rejects it as too few arguments.
  - Program 2: `handler H(n: i64 = 5) for C` with `with H {…}`. honk0 rejects
    it as an unknown identifier `n`.
  (a) Defaults apply everywhere. (b) Forbid them in handlers and proofs, and
  let a capability member use its declaration's default. ★b. Also,
  `program square(n: i64 = 3)` is accepted though §11.3 forbids it, which is
  a honk0 bug.
- **Q14 Type arguments on a non-generic name (`Num<i32>` for
  `type Num = i64`), or on a type parameter (`fn f<T>(x: T<i64>)`, which honk0
  accepts silently).** (a) Reject both: a name takes at most as many
  arguments as its declaration has generics, and a parameter takes none.
  (b) Ignore the extras. ★a. The case eff_alias_type_args_reject depends on
  this.
- **Q15 A `const for <T>` binder named like an enclosing generic `T`.**
  (a) Reject the redeclaration. (b) The inner one shadows. ★a
- **Q16 `..` applied twice.** Written directly as `S....`, or through an
  alias `type A = E..;` then `A..`, honk0 rejects it. Arising by substitution,
  as `T..` with `T := E..`, it is idempotent. (a) Reject when written, and
  stay idempotent under substitution, which is honk0 today. (b) Idempotent
  everywhere. ★a
- **Q17 A struct literal through an alias of a non-struct
  (`type A = i64; A { }`).** (a) Reject: `X {…}` needs a struct or variant.
  (b) Treat it as `default<T>()`. ★a
- **Q18 A binder on a payload-less variant (`D d => …`).** (a) Reject.
  (b) Bind a unit value. ★a
- **Q19 `x as varint`.** (a) Reject: varint is storage-only. (b) Allow it,
  as `i64`. ★a
- **Q20 A handler member that its capability doesn't declare.** (a) Reject.
  (b) Ignore it. ★a
- **Q21 `copy<i64>(x)` and other explicit type arguments to builtins whose
  §12 signature doesn't write `<T>`.** (a) Reject. (b) Accept them as explicit
  instantiation. ★a

## D. Types and inference

- **Q22 [big] Variant-typed values where the ADT is expected.**
  Example: `fn link() -> Fe.Link` whose result is pushed into `Fe[>..]`.
  Another: `[K.Drop, K.Keep]` without an annotation. The spec makes variants
  nominal types (§3.5, §8.2) and never says they convert to their ADT or join
  to it. (a) A variant value converts implicitly to its ADT, and array
  literals and branch joins of one ADT's variants take the ADT. (b) Only
  variant literals are ADT values. ★a. Three coverage cases depend on this,
  and so does every `let x: Shape = Shape.Circle {…}`.
- **Q23 Branch joins of typed numbers of different widths.** Examples:
  `if c { i32v } else { i64v }`, the same with `f32`/`f64`, and
  `i64`/`u64`. (a) Join through the §6.3 widening lattice; a pair with no
  common target is an error. (b) The branches must have identical types. ★a
