# honki misses the root of a key a callee hands its block

Language §9.5 read-back rule 3
(`docs/design/language/09.5-writability.md`) and §9.2 re-binding at one
scope depth (`docs/design/language/09.2-roots-and-depth-check.md`):
`tests/errors_tc/rebind_callee_read_depth.honk` is accepted (`honki
check` exits 0). In `freq.each() { w, c => if c > 1 { best = w; } }`,
`best` is a view of `text` and `w` is a key `dictionary.each`
(`stdlib/dictionary.honk`) reads out of its parameter `d`'s slots and
passes to its block (`F(s.key, &s.val)`), so `w` is rooted at `freq`,
declared deeper than `text`; the case expects "re-binding best with a
reference rooted at a different scope depth is not supported" at 28:42.

`honki/check/funval.honk` (`block_instance`) checks the block as a
function of its own, `w` one of its parameters and `best` a variable it
captures. No requirement carries what a call of the block gives `w`
back through `each`'s call to the argument `freq`, and
`honki/check/nestsum.honk` (`slice_depth_rebind`) judges the re-binding
of a local or of a holder's reference field only, not of a captured
variable.

Fix: root a block parameter at what each call of the block gives it
(here a read-back out of `each`'s `d`, which `each`'s call maps to
`freq`), and judge a captured slice variable's re-binding against that
root's depth where the block is written.
