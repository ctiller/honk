# Data-stack exhaustion as `Check::capacity`, as built

Craig answered `docs/findings/data-stack-exhaustion-evidence.md` with
option 2. honkc implements it only under `--freestanding`
(`docs/findings/freestanding-mode.md`); hosted builds keep guard pages.

* Each region's `end` lies `GS_FS_DS_SLACK` (64 KiB) before its true end.
  `bump` checks a rise of a stack's top before it; `grew` checks a
  prefix's few bytes after, and lowers the top on failure
  (`honkc/cg/cg_stacks.honk`). So a top never passes the end, even after
  a caught failure. A write at the top before its rise is checked first
  (`need`, `need_count`) unless it is at most 4 KiB.
* A failure is `Check::capacity(need, have)`: the bytes wanted and the
  bytes left. §10.4's 2^48 limit already uses that member
  (`docs/design/language/10-compilation-model.md`), so handlers and
  `abortfree` cover it with no new member.
* The guarantee rests on a hand audit of the growth sites. A fresh review
  found three the first audit missed (`resize`'s fill, interpolation's
  copies, C appending to a builder), now checked or, for C, rejected: an
  extern the runtime does not define may not take a `T[>..]&`. A new unchecked site would be a hole.
* A caught `abort`, or `Check::contract`, keeps its message in
  `platform::caught_text` (`stdlib/prelude.honk`), grow-only so its slices
  stay valid. Its region is never given back: once some thousands of
  messages fill its 1 MiB, the next such catch fails inside its handler,
  which nothing catches, and the processor stops. Other `Check` members
  keep no text.
* Not done: honkc proves no bound, so evidence cannot yet remove the
  check.

Unfinished: Craig's answer covers every target, but hosted builds still
stop at a guard page (§9.3, `docs/design/language/09.3-runtime-checks.md`).
Moving them to these checks is the remaining work of that answer.

Question: what is the proof obligation evidence discharges, a bound per
stack or per function?
