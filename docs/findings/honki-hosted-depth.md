# honki runs no recursion deeper than 131072 activations

`docs/design/language/11.3-programs.md` lets `stack(n)` raise a
program's budget, and `tests/programs/program_stack_budget.honk` and
`tests/coverage/cgn_program_stack_shapes.honk` recurse 2,000,000 deep
under `stack(1 << 32)` (four such runs between them). `honki/run/call.honk`
(`HOSTED_DEPTH` in `honki/run/state.honk`) reports a run past 131072
activations "not defined by honki yet": each activation nests the
interpreter's own calls (call_once, run_body, eval, exec, ...).

Lifting the limit alone is no fix. A build with `HOSTED_DEPTH` at 2^40
(2026-11-20) ran `fn depth(n) { if n == 0 { return 0; } return 1 +
depth(n - 1); }` under `stack(1 << 32)` at 100,000, 200,000 and 400,000
deep in 0.85, 1.75 and 3.45 s, peaking at 0.84, 1.68 and 3.35 GB: about
8.4 KB of host memory per activation, so 2,000,000 would take about
17 GB. The full suite on main peaks at 1.10 GB; holding 2,000,000
activations within that leaves about 500 bytes for each, the
interpreter's own frame data included, so shrinking honki's native frames
cannot reach it.

Fix (options, none picked): run calls without nesting the interpreter's
native recursion (an explicit continuation stack across `honki/run/`'s
recursive evaluator: eval, exec, the call path, and every construct that
evaluates a subexpression, about 150 call sites of eval, exec, eval_to,
eval_arg and place), keeping each activation's host memory near
its frame's cells; or keep the limit and list such cases as outside what
honki can run (`docs/design/05-reference-semantics.md` §5.1 puts
threads and a program's own `extern fn` outside honki, not a deep run;
it makes a run a function of its stack parameters).
