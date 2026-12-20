What a global initializer may do

Run with an existing compiler:
  python3 honkc/le/testdata/global_initializers/run.py --honkc /absolute/path/to/honkc --out /new/output/directory

Language §11.1: an initializer may "call Honk functions calling no `extern
fn`", "Unhandled `Abort` (`Check`, effects §3.3, `Check::stack` past budget,
or `abort(...)`) and `exit` are errors", and "Its row is `/ {}`".
Initializers run at compile time; honkc does not run them, so it rejects an
exit or an extern call only where the initializer surely makes one, and a
capability its row lacks wherever one is used.

The rejects call externs on a path the initializer takes (the stdlib's,
named directly or through a function, and the program's own, with and
without a row), use Clock, Stdio and Random unhandled, and call exit
directly or through a function. The accepted programs call pure functions,
one whose row is { Abort }, and handle Clock with a `with` inside the
initializer; and they reach an exit or an extern the initializer does not
get to: on a path not taken, in a with's member never called, after a
nested function's `return ... from`, and after an abort its with unwinds.
Whether an extern call that is reachable but not made is allowed is open
(docs/findings/initializer-extern-reached.md); it is accepted, as before.
The prelude's externs, over which atomics and `with Check` regions are
built, count as no extern fn (tests/globals covers those).
