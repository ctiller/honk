# Whether a concrete struct must keep its demand's markers is unstated

`docs/design/04-proofs-and-lean-kernel.md` §4.1 completes an open struct by
the concrete one of its name; `docs/design/04.4-demands-and-evidence.md`
§4.4 requires only its demanded fields. Neither says whether `tracked`,
`root` or `discharge requires` on the demand bind the concrete struct, or
whether the concrete struct may add them.

Evidence: `honki/check/demands.honk` (`complete_struct`) reports "does not
define this yet" for an open struct so marked, or completed by a concrete
struct whose `tracked` or `root` differs: with `tracked struct S { x: i64,
.. }` and `struct S { x: i64 }`, `let t = s;` then reading `s.x` is not
defined (it runs if `S` is not tracked, and moves `s` if it is).

Options: (a) the concrete struct must repeat them, else an error; (b) it
inherits them; (c) they are the concrete struct's alone.
