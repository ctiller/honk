# 1. Overview

Honk is a systems language in which a program proves the claims that
matter to its authors and leaves the rest to static or run-time checks.
Specifications, proofs, capabilities, and executable code are one language with
one set of types; what exists only for proof erases.

## 1.1 Memory and static safety

There is no general-purpose heap allocator and no garbage collector.
Fixed-size locals live in registers or on the native call stack; variable
and resizable values live on `N` compiler-managed **data stacks**
(virtual-address-space reservations computed statically by the compiler,
bumped on allocation and rewound on scope exit). Growth never moves
elements, so a reference into a data stack is stable for the life of the
value beneath it.

Memory safety is enforced statically through reference root tracking,
shrink rules, borrow rights, and `const` writability rules, with no
run-time reader/writer reference counts. Where static
flow analysis is too conservative to discharge an obligation, an
in-language proof (`by { ... }`) discharges it statically.

## 1.2 Lexical capabilities

A capability is what a function may do beyond computing its result: calls
(`fn` members) and operations that take control (`effect` members) that a
handler answers. A function's signature lists the capabilities it leaves
unhandled after `/` (`/ {}` is the empty row), except `Check`, `Abort`, and
the implicit capability of `return ... from`, which any function may use and
which are always handled. Handlers are
installed over lexical regions with `with` and specialized per calling
context, so every member call lowers AST-to-AST into core constructs:

* **`fn` members and resuming exits** (`resume v`, or `become` of a call)
  lower to direct calls to nested functions.
* **Unwinding exits** (`unwind v`, and `return ... from`, which is sugar for
  one) lower to non-local exits to their region or target, running pending `defer`
  blocks.
* **No suspending operations**: no surface form keeps an operation's
  continuation past its body.

Bounds checks, arithmetic overflow, division by zero, and decidable
contract checks perform the `Check` capability's operations, which
unhandled perform `Abort`, and which are omitted wherever proved
unreachable.

## 1.3 Proofs and lowering

Specifications (`spec fn`), validation demands and lemmas (`proof`), contracts (`requires`,
`ensures`, `invariant`, `decreases`), expression proofs (`e by { ... }`),
refinements (`T where P(it)`), and linear `tracked` values are Honk
constructs. In `honkc`, built-in proof automation (simplification,
congruence closure, `omega` linear arithmetic, certified bit-vector
decision) elaborates surface proofs into a DAG-shared Lean kernel proof
artifact verified by the Lean kernel checker.

The reference checker and the reference interpreter `honki`, reviewed Honk
code, define the language alongside this prose (targets §5). Library
rewrites (such as bounds-check elimination) and target backends
(`lower(p, target)`) take the checked program, its `Fn`s, and owe agreement
with `honki`; a compiler's internal representations are its own.
