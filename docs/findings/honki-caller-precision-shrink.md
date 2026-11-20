# honki keeps no caller precision for a read-back across an excl shrink

Language §9.5 read-back rule 3
(`docs/design/language/09.5-writability.md`) roots a reference read out
of a reference parameter at the parameter's root, inexact, "retaining
caller precision in non-recursive functions when the argument names an
unaliased local holder with a single recorded target root". In each of
`tests/lifetimes/class_read_views.honk` (158:9),
`tests/lifetimes/class_copy_views.honk` (176:5) and
`tests/lifetimes/class_copy_carried.honk` (166:5), `follow(ns: excl
N[>..]&)` reads `ns[1].next` and then clears `ns`; its one caller passes
`excl nodes`, whose only recorded link store is `nodes[1].next .=
&linked`, a separate local. `honki check` rejects each clear (the first: "cannot
clear ns while n is still used: it may hold a reference or slice into it
(§5.1)"): `honki/check/shrinks.honk` judges the callee's shrink against
the parameter's whole class without consulting what the call sites'
holders recorded.

Fix: for a non-recursive callee, judge such a shrink per call, with the
read-back's root taken from the argument holder's store records when
they name one root (as `honki/check/indexing.honk` does for `index_of`
requirements), and keep the class-wide judgment otherwise.

`follow`'s body is judged before `main`'s call is checked.
`honki/check/heldfield.honk` defers a like judgment for a reference
parameter's field until every call is checked (`PU_HELD`, against
`Prog.pprec`), but `note_precision` (`honki/check/postuse.honk`) raises
`pprec` only for an argument that is a plain local; a call passing
anything else, a recursive callee or one used as a function value would
have to keep the class-wide judgment here.
