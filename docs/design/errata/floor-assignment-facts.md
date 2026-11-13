# The prover floor names no fact from assignment

Proofs §4.2's floor lists no fact from an initialization or assignment (or
a `let` bound to a call), so `tests/proofs/floor_facts_ok.honk`'s bare
`invariant 0 <= i` is outside the floor at entry (after `var i = 0`) and at
the back-edge (after `i++`), and its ok oracle does not follow for a
compiler at the floor. Fix: the floor includes those facts.
