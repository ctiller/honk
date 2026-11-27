# SpirV backend defects that no Honk program reaches

A review of `honkc/be/spv/` at main 47b4b722d found these defects. None of
them can have an acceptance case under `tests/`, because no program reaches
them or they change nothing a program can observe. Their tests belong in
the module's own `honkc/be/spv/test.honk`, whose oracle is the IR
interpreter (`honkc/be/README.md`, Testing).

* `br_table` with an i8 index and 256 entries goes to the default
  (`honkc/be/spv/gen.honk`). `honkc/be/lower/` emits no `br_table`, and
  `honkc/be/opt/brtab.honk` only removes them.
* Trapping f32-to-i8/i16 conversion traps at -128.5 where the interpreter
  truncates (`honkc/be/spv/ops2.honk`). `honkc/be/lower/` emits only the
  saturating conversions to 64 bits.
* `call_indirect` at a function's address plus 8 calls that function
  (`honkc/be/spv/func.honk`). Function addresses come only from
  `sym_addr`; a program cannot offset one.
* An out-of-bounds heap access lets the rest of its case run
  (`honkc/be/spv/mem.honk`). Programs reach this only through a data stack
  overrun. `honkc/driver/stage_spv.honk` reports that trap as unsupported,
  not as an outcome, so no case can compare it.
* Recursive functions' frames are 8-aligned, not 16
  (`honkc/be/spv/rec.honk`). Programs cannot observe an address's
  alignment, and the heap's word read-modify-writes accept any.
* NoContraction is put on integer conversions and float comparisons
  (`honkc/be/spv/bin.honk`), where it has no effect.

See also `docs/findings/handler-in-recursion-uncovered.md`, the review's
one defect that a program reaches.
