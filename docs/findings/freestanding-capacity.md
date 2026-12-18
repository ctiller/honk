# Fixed sizes under `build --freestanding`, and what shares them

`docs/findings/freestanding-mode.md` gives honkc's runtime fixed storage.
`docs/design/language/09.3-runtime-checks.md` does not say how a program
learns what it needs, nor that an entry may fail for what another holds.

* **Native stack.** `Check::stack` compares the room left with a bound,
  not with use: for each call, a 16-byte slot for every C local and
  struct literal, every argument and result again (a C compiler may copy
  each), and 4 KiB; an extern's own frame is in none. Measured on gcc and
  clang, not proved. The default 64 KiB (`GS_FS_HOST_STACK`,
  `GS_FS_TRAP_STACK`) so holds about 12 calls deep, however small: 13
  small calls fail `Check::stack` at entry, using 1 KB. A program may
  pass at `-O1` and fail at `-O0`. Size an export's or trap
  fn's stack as its bound plus 16 KiB plus four of each argument it
  passes by value (up to the native value limit) and of its result
  (twice those, 4 KiB and 8 KiB must fit, or the C does not compile);
  `os/hv/build.sh` gives 960 and 512 KiB.
* **Handlers.** A trap fn shares with the code it stopped the 64 nested
  `with Abort` or `with Check` regions, the 4096 active defers, the heap,
  and the one unwind and one emergency stack (64 KiB each). With 64
  regions open, a trap that opens one stops the processor; so does its
  handler when it needs a stack the stopped code's handler is on.
* **`honk_exit`, and `honk_init` when it would initialize,** stop the
  processor if an entry has not returned: they would take its data
  stacks. So a host that abandons an entry (a trap that may not return,
  `docs/findings/trap-fn.md`) cannot restart the program. A hosted
  `--lib` program checks nothing and goes on with lost data;
  `docs/design/language/07.11-c-exports.md` does not forbid it.

Should honkc report each entry's bound? Should traps have regions and
stacks of their own? Should a host be able to abandon its entries? Should
§7.11 forbid `honk_exit` while an export runs, hosted too?
