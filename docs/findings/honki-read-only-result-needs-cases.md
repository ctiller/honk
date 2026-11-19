# Passing the read-only-result cases needs reject cases for each write

`tests/errors_tc/return_const_parameter.honk`,
`dispatch_result_writable.honk`, `dispatch_result_positions.honk` and
`slice_move_source_shrink.honk` (all `tests/errors_tc/`) need honki to
accept a callee such as `fn f(xs: const u8[:]) -> u8[:] { return xs; }`,
which `docs/design/language/09.5-writability.md` (§9.5) allows: its
result is read-only "if any return path is read-only"
(`honki-read-only-slice-result.md`: honki rejects it at the return).

Accepting it is sound only if honki then rejects every write through
that result, which §9.5 does ("const is transitive"; a variable "inherits
const when initialized from a read-only expression"; parameters
specialize to the caller's constness), in any declaration order (§7.1),
for `f` and for a function forwarding its result at any depth:
`let`/`var v = f(..)`; `s = f(..)` into a `u8[:]` variable; `f(..)[0] =`;
`f(..)[1..]` and views of it; `a[..].f()` (§7.1); a block, `if` or
`match` giving `f(..)`; one of several results (`let k, v = t(..)`); a
field (`B { s: f(..) }`); a copy (`let u = v;`); an argument to a
parameter written through (`w(f(..))`, `w(v)`); and the same for a
`-> T&` result (`g(n) = 5`, `n.g() = 5`). honki rejects a `T[:]` callee
at its return, so none of these is reached; it accepts a `-> T&` one and
then accepts `g(n) = 5` and `n.g() = 5`. A branch closing most of them
was declined twice: each form changes verdicts no case pins.

Fix: add a rejection case under `tests/` for each form above, then
accept such a callee and judge them all once every body is checked.
