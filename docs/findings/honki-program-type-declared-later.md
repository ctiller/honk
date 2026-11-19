# `Program<p>` is an unknown type before program p is declared

Language §11.1 (`docs/design/language/11.1-modules-and-globals.md`): top-level
declarations are order-independent, and the built-in `Program<p>`
(§11.3) is in the prelude scope. `tests/coverage/eff_program_handle_type.honk`
passes; moved after `fn go(h: Program<square>)`, its `program square`
makes `honki check` reject the program at that parameter with "unknown
type: Program" (`honki/tools/metamorphic.py`, transform `reorder`).

Fix: resolve `Program<p>` against every program of the program, declared
before or after the type that names it.
