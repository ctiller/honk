# Proved over the code

Theorems in Lean 4 about the functions themselves: `honkic`
([../../honkic/](../../honkic/README.md)) writes the Honk source of a pass
and of the machine model as Lean definitions, and the files here state and
prove claims over those definitions. Nothing here restates a pass or the
model; [gate.sh](gate.sh) fails when a miscompile is put into the pass.

## What is proved

| Theorem | Says | Over |
|---|---|---|
| `Proofs.mov_rr_moves` ([MovRR.lean](MovRR.lean)) | for every width of a general register (8, 16, 32, 64 bits), every pair of the 16 registers and every machine that takes a step and has at its `rip` the bytes `x64::mov_rr` writes for the move: one `x64m::step` leaves the destination with the moved value (`movSpec`), passes the instruction, spends one unit of fuel, and changes nothing else | `x64::mov_rr` and what it calls (`honkc/be/x64/x64_enc.honk`, `x64.honk`); `x64m::step` and what it calls (`machine/x64/`) |
| `Proofs.mov_rr_alone` | its conditions can be met: a machine that holds the move alone, at `CODE_BASE`, is such a machine | the same, and `x64m::window` |
| `Proofs.alu_rr_steps` ([AluRR.lean](AluRR.lean)) | for `add`, `sub` and `cmp` of two registers, every width, register pair, and machine that takes a step, has `x64::alu_rr`'s bytes at its `rip` and does not record its draws: one `x64m::step` is `aluSem`: the result and all six flags as `x64m::eval_add` and `eval_sub` compute them, the destination written (not for `cmp`), `rip` past the instruction, nothing else. The flags are in the model's words, not yet a specification of their own; `and`, `or`, `xor` (which leave AF undefined) are not proved | `x64::alu_rr` and what it calls; `x64m::step` and what it calls |
| `Proofs.mov_mr_stores` ([MovMem.lean](MovMem.lean)) | for every width, base register `b`, register `r`, displacement that fits 32 bits (the encoder takes no other), and every machine that takes a step and has at its `rip` the bytes `x64::mov_mr` writes for `mov [b + disp], r`: one `x64m::step` is `storeMem`: the low bits of `r` written by `x64m::write_mem` at `b` plus the displacement, `rip` past the instruction where the write succeeds, and nothing else | `x64::mov_mr`, `enc_rm`, `amode` and what they call; `x64m::step` and what it calls, down to `write_mem`, which is not unfolded |
| `Proofs.mov_rm_loads` | the same for the load `mov r, [b + disp]`: one step is `loadMem`: `x64m::read_mem` at `b` plus the displacement, and where the read succeeds `r` takes the value at its width and `rip` passes the instruction | `x64::mov_rm` and the same; `read_mem` is not unfolded |
| `Proofs.mov_mr_writes`, `mov_rm_reads` ([StoreLoad.lean](StoreLoad.lean)) | the store and the load down to memory: on a laid-out machine whose first region covering the range is one writable (readable) region, one step of the store writes the register's low bytes at their places in it, low byte first, and one step of the load leaves the register with the written bytes there joined; `rip` passes the instruction, one unit of fuel is spent, nothing else differs | the two theorems above with `write_mem_in` and `read_mem_in` |
| `Proofs.disp8_low8`, `disp32_bytes` ([Disp.lean](Disp.lean)) | a displacement that fits a byte, or 32 bits, is what the decoder makes of the one or four bytes the encoder writes for it | `x64m::sext_val` and the joins of `fetch_u16` and `fetch_u32` |
| `Proofs.codeAt_of_bytes` ([Window.lean](Window.lean)) | where `x64m::peek_exec` gives the bytes `bs` (at most 15) at a machine's `rip` and the addresses after it, and ends in no Check at any address, the machine's window at `rip` starts with `bs`: the condition `CodeAt` of the theorems above | `x64m::window` and `peek_exec`, which is not unfolded |
| `Proofs.codeAt_of_region`, `readable_of_laid` ([Layout.lean](Layout.lean)) | on a machine whose regions lie within its memory (`Laid`), `x64m::find_byte` and `peek_exec` end in no Check; and where the first region covering each address of an instruction is executable and holds its bytes, written, the window at `rip` starts with them. `laid_alone`: a machine holding its code alone is laid out | `x64m::find_byte`, `peek_exec`, `window` |
| `Proofs.write_byte_in`, `read_byte_in` ([Bytes.lean](Bytes.lean)) | on a laid-out machine, where the first region covering an address grants what is asked: `x64m::write_byte` writes the byte at the address's place in that region and nothing else, and the machine stays laid out; `x64m::read_byte` gives a byte that was written, the machine unchanged | `x64m::write_byte`, `read_byte`, `find_byte` |
| `Proofs.write_mem_in`, `read_mem_in` ([Mem.lean](Mem.lean)) | on a laid-out machine, where the first region covering each byte of a range is one region that grants what is asked: `x64m::write_mem` writes the value's bytes at their places in it, low byte first, and nothing else; `x64m::read_mem` gives the written bytes there joined, low byte first, the machine unchanged. For every size | `x64m::write_mem`, `read_mem`, `check_range` and what they call |
| `Proofs.step_decoded` ([Step.lean](Step.lean)) | for any machine that takes a step and any window `f` that decodes: where `x64m::window` gives `f` at `rip`, a step executes what `f` decodes to | `x64m::step`, `decode`, `window`, `decode_window`, `exec_insn` |

"Has the bytes at its `rip`" is `CodeAt`: `x64m::window` at `rip` starts
with them. `codeAt_of_bytes` and `codeAt_of_region` bring that down to
the machine's regions and memory. That the machine `x64m::init_machine`
makes is laid out with the program's bytes in its code region is not
proved yet. The
theorems rest on Lean's axioms `propext`, `Quot.sound` and
`Classical.choice`.

## What is trusted

* Lean's kernel.
* `honkic` and `honkic/Honk.lean`: that the Lean definitions mean what the
  Honk means. Checked, not proved: the Lean of `machine/x64` reproduces the
  recorded hardware runs (`honkic/gate.sh`), and the Lean of `x64::mov_rr`,
  `mov_rm`, `mov_mr` and `alu_rr` writes the bytes the Honk writes: all
  1024 register moves, all 8192 register operations, and the memory forms
  for every width, register and base register with nine displacements (`gate.sh` here,
  [enc_dump.honk](enc_dump.honk) against [EncDump.lean](EncDump.lean)).
* `machine/x64`: that the model is the processor (its own evidence gate).
* The statement: `movSpec`, `onlyCode` and `moved` in `MovRR.lean` are the
  claim, and are short enough to read.

## How the proofs work

`kernel_rfl` ([Kernel.lean](Kernel.lean)) closes `a = b` by having Lean's
kernel run both sides. The instruction's bytes are known, so the kernel
runs the encoder, the decoder and the executor on them; the machine and
the rest of the window are not, and are carried along as they are, so one
run speaks for every machine. The claim is split into its cases by width
and register (`fin16`): 1024 runs, about a minute. Where the model
computes a value in other words than the statement's (`movModel` and
`movSpec`), a lemma about bit vectors joins them.

Where an operand is not known (a displacement), the encoder's tests of it
are first rewritten from hypotheses, by `simp only` over the few functions
that make them; its bytes are unknown bytes of the window, which the
kernel carries through the decoder (honkic writes a conditional that
computes nothing checked as a term, so that it can); and what the decoder
makes of them is joined to the operand by a lemma (`disp8_low8`: checked
on all 256 bytes; `disp32_bytes`: arithmetic on the bytes as base-256
digits). A read or write of memory is stated
through the model's own `read_rm` and `write_rm`, which the kernel leaves
standing.

Where the model asks something of the machine that is not known (whether
it records its draws, before a flag is written), the machine is given
with that field set (`quiet`), and the theorem is carried to every machine
whose field has that value. Where the model draws (a flag an instruction
leaves undefined), the kernel cannot run it to a value: those
instructions need a statement that follows the model's draw.

That works because `x64m::decode_window` reads a window of bytes and no
machine (`machine/x64/insn.honk`), and `step_decoded`, proved once by
ordinary rewriting over the small functions around it, carries a fact
about a window to a fact about a step.

Lean's `simp` does not get through the decoder (2,000,000 steps without
ending, measured); the kernel takes a fraction of a second.

What walks the machine's regions or memory is proved by ordinary
induction instead (`Layout.lean`, `Bytes.lean`, `Mem.lean`): the loop is
unfolded, its list generalized, and each turn rewritten from the
hypotheses about that turn, with the machine general where the loop
changes it.

To add an instruction: have honkic write its encoder (`--root` in
`gate.sh`), state what `exec_insn` of its decoded window gives in the
model's own words, prove it by `kernel_rfl` over its finite operands,
join it with `step_decoded`, and add mutations of its encoder to
`gate.sh` that must fail.

## Running

`bash verify/proved/gate.sh` (needs `lean` 4.33 and a built `honk0`; about
35 minutes, mutations four at a time): the proofs, 27,648 encodings
compared, and mutations that must each fail at the proof: eleven
miscompiles in the encoder's source, twelve wrong models, a mistranslating
`honkic`, and two weaker statements.
