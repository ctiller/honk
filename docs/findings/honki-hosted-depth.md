# honki runs no recursion deeper than 131072 activations

`docs/design/language/11.3-programs.md` lets `stack(n)` raise a
program's budget, and `tests/programs/program_stack_budget.honk` and
`tests/coverage/cgn_program_stack_shapes.honk` recurse 2,000,000 deep
under `stack(1 << 32)`. `honki/run/call.honk` (`HOSTED_DEPTH` in
`honki/run/state.honk`) reports a run past 131072 activations "not
defined by honki yet": each activation nests the interpreter's own
calls, several KB of host memory, so 2,000,000 would take gigabytes.

Lifting the limit alone is no fix: a build with `HOSTED_DEPTH` at 2^40
(2026-11-20) ran each case past a 4 GB memory cap within 2.5 s and was
killed there, where honki now reports "not defined".

Fix: run calls without nesting the interpreter's native recursion (an
explicit continuation stack), or keep the limit and list such cases as
outside what honki can run.
