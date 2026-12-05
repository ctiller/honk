# Design

What must be. Each top-level section is one file with its subsections,
unless it is longer than 7 KB; then each subsection is a file, and the
section's own text is a file too or, where it has none, heads its first
subsection's. A file is named by the first section it holds, and a
citation such as "language §3.8" or "effects §3.2" names a topic and a
heading. This file is an index.

## overview

* [1. Overview](01-overview.md)

## language

The base language reference:

* [1. Core concepts](language/01-core-concepts.md) (§1.1 Size classes; §1.2 Memory model; §1.3 The stack invariant)
* [2. Lexical structure and syntax style](language/02-lexical-structure.md) (§2.1 Source frontmatter; §2.2 Literals; §2.3 Expressions and statements; §2.4 Type syntax; §2.5 Evaluation order)
* [3.1 Scalars](language/03.1-scalars.md)
* [3.2 Structs](language/03.2-structs.md)
* [3.3 The array family](language/03.3-the-array-family.md)
* [3.4 Placement rules](language/03.4-placement-rules.md)
* [3.5 Algebraic data types](language/03.5-algebraic-data-types.md)
* [3.6 varint fields](language/03.6-varint-fields.md)
* [3.7 Strings](language/03.7-strings.md)
* [3.8 References](language/03.8-references.md)
* [3.9 Relative references](language/03.9-relative-references.md)
* [3.10 Slices](language/03.10-slices.md)
* [3.11 Index and bound types](language/03.11-index-and-bound-types.md)
* [4.1 Values and passing by size class](language/04.1-values-and-passing.md)
* [4.2 Construction contexts](language/04.2-construction-contexts.md)
* [4.3 The in-place construction guarantee](language/04.3-in-place-construction.md)
* [4.4 Assignability](language/04.4-assignability.md)
* [4.5 Equality and comparison](language/04.5-equality-and-comparison.md)
* [5.1 Grow-only arrays](language/05.1-grow-only-arrays.md)
* [5.2 Grow-shrink arrays](language/05.2-grow-shrink-arrays.md)
* [5.3 Limited arrays](language/05.3-limited-arrays.md)
* [6.1 Operators](language/06.1-operators.md)
* [6.2 Integer semantics](language/06.2-integer-semantics.md)
* [6.3 Conversions](language/06.3-conversions.md)
* [6.4 Control expressions](language/06.4-control-expressions.md)
* [6.5 `for`](language/06.5-for.md)
* [6.6 `defer`](language/06.6-defer.md)
* [7.1 Declarations and generics](language/07.1-declarations-and-generics.md)
* [7.2 Parameter passing](language/07.2-parameter-passing.md)
* [7.3 Return values and result placement](language/07.3-returns-and-placement.md)
* [7.4 Growing through a reference](language/07.4-growing-through-references.md)
* [7.5 Nested functions and free variables](language/07.5-nested-functions.md)
* [7.6 Static function values](language/07.6-static-function-values.md)
* [7.7 Generics and monomorphization](language/07.7-generics-and-monomorphization.md)
* [7.8 Recursion](language/07.8-recursion.md)
* [7.9 `return ... from`](language/07.9-return-from.md)
* [7.10 `extern fn`](language/07.10-extern-fn.md)
* [7.11 Exporting Honk functions to C](language/07.11-c-exports.md)
* [7.12 Tail calls: `become`](language/07.12-tail-calls.md)
* [8. ADTs in use](language/08-adts-in-use.md) (§8.1 `match`; §8.2 Case functions)
* [9.1 The outlives rule](language/09.1-outlives-rule.md)
* [9.2 Roots and the depth check](language/09.2-roots-and-depth-check.md)
* [9.3 Runtime checks](language/09.3-runtime-checks.md)
* [9.4 Type-safe reuse and stale references](language/09.4-type-safe-reuse.md)
* [9.5 Writability](language/09.5-writability.md)
* [9.6 Borrow rights](language/09.6-borrow-rights.md)
* [9.7 Inferred and declared rights](language/09.7-inferred-and-declared-rights.md)
* [9.8 Linear resources and counted ownership](language/09.8-linear-resources.md)
* [10. Compilation model](language/10-compilation-model.md) (§10.1 Call-graph order; §10.2 Monomorphization; §10.3 Stack assignment; §10.4 Runtime environment; §10.5 Bounds-check elimination)
* [11.1 Modules and globals](language/11.1-modules-and-globals.md)
* [11.2 Concurrency](language/11.2-concurrency.md)
* [11.3 Programs](language/11.3-programs.md)
* [12. Builtins and the standard library](language/12-builtins-and-stdlib.md)
* [12.2 Math and bit counts](language/12.2-math.md)
* [13. Representation and calling convention](language/13-c-representation.md) (§13.1 Data stacks; §13.2 Value layouts; §13.3 Calling convention; §13.4 Guard pages)
* [14. Grammar](language/14-grammar.md)
* [14.1 Statements and expressions](language/14.1-statements-and-expressions.md)

## capabilities, proofs, targets, and bootstrap

* [3. Capabilities and lowering](03-effects-and-lowering.md) (§3.1 Surface syntax)
* [3.2 AST-to-AST lowering](03.2-ast-lowering.md)
* [3.3 The `Check` and `Abort` capabilities](03.3-check-effect.md)
* [3.4 Handler scope](03.4-handler-scope.md)
* [3.5 Platform capabilities and `Foreign`](03.5-platform-effects.md)
* [3.6 Entry points and defaults](03.6-entry-points.md)
* [3.7 Capability instances and pools](03.7-capability-instances.md)
* [4. Proofs and the Lean kernel](04-proofs-and-lean-kernel.md) (§4.1 Surface proof language)
* [4.2 Proof automation](04.2-proof-automation.md)
* [4.3 DAG-shared proof artifact and Lean kernel checkers](04.3-proof-artifact.md)
* [4.4 Validation demands and evidence hierarchy](04.4-demands-and-evidence.md)
* [4.5 Fuzzing](04.5-fuzzing.md)
* [4.6 Spec types](04.6-spec-types.md)
* [4.7 Evidence spelling](04.7-evidence-syntax.md)
* [4.8 Evidence scope](04.8-evidence-scope.md)
* [5. Reference semantics](05-reference-semantics.md) (§5.1 The reference checker and `honki`)
* [5.2 Demands through `honki`](05.2-demands-through-honki.md)
* [5.3 Compiled code and `lower`](05.3-compiled-code-and-lower.md)
* [5.4 The trusted base](05.4-trusted-base.md)
* [5.5 Runs and the tape](05.5-runs-threads-and-the-tape.md)
* [5.6 Lowering targets and shaders](05.6-targets-and-shaders.md)
* [Compilers and stages](06-bootstrap-roadmap.md)
* [7. Tools](07-tools.md)
* [7.1 Commands](07.1-commands.md)
* [7.2 Diagnostics](07.2-diagnostics.md)
* [7.3 Exit status](07.3-exit-status.md)
* [7.4 Language server](07.4-language-server.md)
* [7.5 Obligations](07.5-obligations.md)
* [7.6 `honk0`'s subset](07.6-honk0-subset.md)
* [7.7 Formatting: `honkfmt`](07.7-formatting.md)

## findings and open questions

* [Open findings](../findings/), one file each
* [Open questions](open-questions.md)
