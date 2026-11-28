# May a `Check` or `Abort` handler member resume?

`docs/design/03.3-check-effect.md` declares every `Check` member and
`Abort::abort` with `ensures false`, and `docs/design/03-effects-and-lowering.md`
§3.1 says `ensures false` means the operation never resumes. Contracts are
assumed, not checked, in admit mode (§3.1, proofs §4), so an admit-mode
program can write `effect index(i: i64, len: i64) { resume 0 }`.
`docs/design/language/09.3-runtime-checks.md` ("Custom `with` handlers") also
lists "resumes" among the exits a check's handler member may take.

Implementations today: honki runs the member after the region ends and, when
it resumes or falls through, carries the original failure on outward
(`honki/run/effects.honk`, handle_failure). honkc's catch frames run the
member after the longjmp, so a resume returns its value as the region's.

Question: in admit mode, is `resume` in a Check or Abort member a compile
error, does the failure carry on outward (to the next handler, else the
report and exit 70), or does the operation really resume? honkc's
control-flow lowering of effects (honkc/le/EFFECTS.md) gives a resuming
member's normal successor whichever behaviour is chosen.
