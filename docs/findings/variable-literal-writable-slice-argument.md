# Where a literal passed to a non-`const` slice parameter is rejected

`tests/errors_tc/variable_literal_slice_argument.honk` passes
`[Txt { .. }, Txt { .. }]` to `fn mutate(ts: Txt[:])`, which writes
`t.n = 9` through it, and expects "cannot assign" at that write (14:47).
`honki check` rejects the call's literal instead (16:21, "an array literal
of variable-size elements is a Txt[], built only in a construction
context").

The specification reads both ways:

* `docs/design/language/04.2-construction-contexts.md` lets a literal be a
  read-only temporary only "in any read-only expression context", naming
  "the argument to a `const` slice parameter", and makes "a writable slice
  view of a temporary literal" a compile error: the call, which asks for
  a writable view;
* `docs/design/language/09.5-writability.md` has a parameter written
  `u8[:]` "specialize to the caller's constness ... (mutating a read-only
  argument fails compilation for that specialization, reporting the full
  call chain)": a read-only specialization, rejected at the write.

Options: (a) a literal at a non-`const` slice parameter is a read-only
argument, the write the error (the case stands; say so in §4.2); (b) it
is a writable view of a temporary, the call the error (move the case's
line, column and message to the literal).
