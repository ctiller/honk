# Check::stack is handed to `with Abort` frames

`docs/design/language/09.3-runtime-checks.md` says that under `with Abort`
every check is handled except Check::stack, whose unhandled form never
reaches Abort. The C runtime's `gs_catch_throw`
(`crates/honk0/src/runtime/catch.rs`) sends any failed check, Check::stack's
kind 7 included, to the nearest Abort frame when no Check frame is installed, so a stack overflow
inside `with Abort` is caught there instead of ending the program with
`native call stack overflow`. No acceptance case covers a stack overflow
inside `with Abort` alone.

honki does the same: `honki/run/effects.honk` (around line 90) gives any
`OUT_CHECK`, CK_STACK included, to a CAP_ABORT entry. A `stack(4096)`
program recursing inside `with Abort { effect abort(msg) { unwind -3 } }`
prints `-3` on honki, C and x64 alike; 09.3 and 03.3 predict
`native call stack overflow` and exit 70.

Question: does honki change to match 09.3, or 09.3 to match honki? Until
then, step 2b's handler cannot skip Abort frames (honkc/ARCHITECTURE.md §5).
