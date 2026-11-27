# Reference source exceeds the repository size gate

At upstream `121ed87ba656018c063fc510896508bbb7d05ea1`,
`honki/check/retroots.honk` has 814 physical lines. The unchanged
`crates/honk0/tests/repo_gates.rs` counts `content.lines()` and rejects
it against 750. `docs/rules/README.md` caps code at 750 LOC.

The file has 603 nonblank, noncomment lines. Treating that alternative
count as a passing gate would change its established measurement.
Split the reference implementation along semantic module boundaries
through contract review, or resolve the policy/tool measurement
mismatch independently. Preserve the failing gate meanwhile.
