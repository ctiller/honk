# Fixed sizes under `build --freestanding`, and what shares them

`docs/findings/freestanding-mode.md` gives honkc's runtime fixed storage.
`docs/design/language/09.3-runtime-checks.md` does not say how a program
learns what it needs, nor that an entry may fail for what another holds.

* **Native stack.** `Check::stack` compares the room left with a bound,
  not with use: for each call, every C local (a struct result counts
  twice) and 4 KiB for what the C compiler adds. The default 64 KiB
  (`GS_FS_HOST_STACK`, `GS_FS_TRAP_STACK`) so holds about 12 calls deep,
  however small their frames: an export calling through 13 small functions
  fails `Check::stack` as it is entered, though it would use 4 KB. Calls
  honkc inlines cost nothing, so the same program may pass at `-O1` and
  fail at `-O0`, or differ by C compiler. Size the stacks as 8 KiB, plus
  4 KiB and the locals of each call on the deepest chain; `os/hv/build.sh`
  gives 960 and 512 KiB. A struct an export returns must fit twice: a C
  compile error if not.
* **Handlers.** A trap fn shares with the code it stopped the 64 nested
  `with Abort` or `with Check` regions, the one unwind stack and the one
  emergency stack (64 KiB each). With 64 regions open, a trap that opens
  one stops the processor; so does its handler when it needs a stack the
  stopped code's handler is on. `docs/findings/trap-fn.md` promises only
  that a trap cannot reach those handlers.
* **`honk_exit` and `honk_init`.** Called from an extern while an export
  or trap fn is stopped in it, they stop the processor: they would take
  the data stacks of the stopped code. A hosted `--lib` program does not
  check this and goes on with lost data;
  `docs/design/language/07.11-c-exports.md` does not forbid it.

Should honkc report each entry's bound, so that a build can size its
stacks? Should regions and unwind stacks be reserved for traps? Should
§7.11 forbid `honk_exit` while an export runs, hosted too?
