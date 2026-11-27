# Math functions on targets without `extern fn`

`stdlib/math.honk` binds `sqrt`, `sin` and the rest as `extern fn … / {}`
to the C runtime, and `docs/design/language/12-builtins-and-stdlib.md`
says math library calls bind via `extern fn` with an empty row. A SpirV or
WGSL program cannot call C, so these calls have no lowering there.

Options (none picked):

* (a) the math functions become built-ins (`docs/design/language/12.2-math.md`
  gives their results), lowered natively per target (GLSL.std.450 on
  SpirV, the C runtime elsewhere);
* (b) they stay `extern fn`, and a target maps named externs to its own
  instructions;
* (c) they are written in Honk, so every target compiles the same code.

For (a) and (b): whether a target whose instruction is less precise than
§12.2 may use it, and how `honki` agrees with it.
