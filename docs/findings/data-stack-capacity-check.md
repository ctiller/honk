# Data-stack exhaustion as `Check::capacity`, as built

Craig answered `docs/findings/data-stack-exhaustion-evidence.md` with
option 2. honkc implements it only under `--freestanding`
(`docs/findings/freestanding-mode.md`); hosted builds keep guard pages.

* Each region's `end` lies `GS_FS_DS_SLACK` (64 KiB) before its true end.
  Every bump of a stack's top is followed by a check (`bump` in
  `honkc/cg/cg_stacks.honk`). A write at the top before its bump is
  checked first (`need`) when its size is not known small. So nothing is
  written past a region.
* A failure is `Check::capacity(need, have)`: the bytes wanted and the
  bytes left. That is the member §10.4's 2^48 limit already uses
  (`docs/design/language/10-compilation-model.md`), so handlers and
  `abortfree` cover it with no new member.
* Not done: honkc proves no bound, so evidence cannot yet remove the
  check. Its growth sites were audited by hand, and a new one that
  writes before checking is a silent hole.

Questions:

1. Should hosted targets fail `Check::capacity` too, instead of a guard
   trap (§9.3, `docs/design/language/09.3-runtime-checks.md`)?
2. What is the proof obligation evidence discharges: a bound per stack, per
   function?
