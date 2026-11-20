# honki keeps no caller precision for a read-back across an excl shrink

Language §9.5 read-back rule 3
(`docs/design/language/09.5-writability.md`) roots a reference read out
of a reference parameter at the parameter's root, inexact, "retaining
caller precision in non-recursive functions when the argument names an
unaliased local holder with a single recorded target root". In
`tests/lifetimes/class_read_views.honk` (158:9), `class_copy_views.honk`
(176:5) and `class_copy_carried.honk` (166:5), `follow(ns: excl
N[>..]&)` reads `ns[1].next` and clears `ns`; its one caller passes
`excl nodes`, whose only link store is `nodes[1].next .= &linked`.
`honki/check/shrinks.honk` judges the clear against the parameter's
class and rejects it.

The per-call judgment needs facts from callers that honki checks after
the callee, and main stops at the callee's error. Both ways tried check
later bodies main never reaches: holding the error while checking on
(declined, `honki-growshrink-caller-class-wording.md`), and a hold
reported at the first call or other diagnostic that keeps it (branch
`hk5-p3b-hold`). With
`fn later_crash() -> i64 { let arr: i64[2] = [1, 2]; let z = arr[5];
return z; }` added before `main` (`honki-constant-index-move-crash.md`),
main gives each case's error above (exit 1); the hold build exits 70
("index 6 out of bounds", `honki/check/moves.honk`) on `class_read_views`
and `class_copy_views`, and accepts `class_copy_carried` (exit 0).

Options, not picked: a pass gathering call-site facts (argument holder,
its store records, loops, aliasing) before bodies are checked; checking
callers before callees; deciding at the end only when no later body can
fail or crash.
