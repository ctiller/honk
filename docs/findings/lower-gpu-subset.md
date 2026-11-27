# Which programs lower to SpirV

`docs/design/05-reference-semantics.md` §5.1: the SpirV backend "requires
a program without a recursive cycle". Nothing else says what a SpirV
program may contain, and GPU code cannot do much of what host code does.

Points to settle, each as a backend `requires` or a rejection:

* Storage: grow-only, grow-shrink and limited arrays
  (`docs/design/language/05.1-grow-only-arrays.md`), pools, references
  into a program's own stacks, strings; which live in function memory,
  which in workgroup or storage buffers, and which are rejected.
* Scalars: `i64`/`u64` and `f64` need the Int64/Float64 capabilities, which
  devices may lack; `i8`/`i16` likewise.
* Effects: `Check` failures and `Abort` (`docs/design/03.3-check-effect.md`)
  cannot unwind on a GPU; does an invocation trap, write a status word,
  or is a program with a reachable `Check` rejected unless proven
  `abortfree`? `print` and the other platform capabilities
  (`docs/design/03.5-platform-effects.md`).
* Calls: function values, `extern fn` (none on a GPU), tail calls, threads.
* Floats: whether SpirV's relaxed precision and denormal flushing are
  allowed, against `docs/design/language/12.2-math.md`'s results (cf. the
  open float-choice question in §5.1's design debt).

Related: `docs/findings/lower-binding-times.md`,
`docs/findings/lower-math-builtins.md`.
