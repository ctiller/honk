# Check::stack is handed to `with Abort` frames

`docs/design/language/09.3-runtime-checks.md` says that under `with Abort`
every check is handled except Check::stack, whose unhandled form never
reaches Abort. The C runtime's `gs_catch_throw`
(`crates/honk0/src/runtime/catch.rs`) sends any failed check, Check::stack's
kind 7 included, to the nearest Abort frame when no Check frame is installed, so a stack overflow
inside `with Abort` is caught there instead of ending the program with
`native call stack overflow`. No acceptance case covers a stack overflow
inside `with Abort` alone.
