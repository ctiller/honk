# Proved over the code

Theorems in Lean 4 about the functions themselves: `honkic`
([../../honkic/](../../honkic/README.md)) writes the Honk source of a pass
and of the machine model as Lean definitions, and the files here state and
prove claims over those definitions. Nothing here restates a pass or the
model; [gate.sh](gate.sh) fails when a miscompile is put into the pass.

## What is proved

[THEOREMS.md](THEOREMS.md) lists each theorem, what it says and over which
functions. In short: one `x64m::step` of what the x64 encoder writes for a
register move (`mov_rr`), a constant into a register (`mov_ri`), a store
and a load through a base register and displacement (`mov_mr`, `mov_rm`),
and `add`, `sub` and `cmp` between registers (`alu_rr`) does what the
instruction should, on every machine that has those bytes at its `rip`;
and what that condition and the model's memory come to on a machine whose
regions lie within its memory. No pass is proved: these are five functions
of the encoder.

## What is trusted

* Lean's kernel.
* `honkic` and `honkic/Honk.lean`: that the Lean definitions mean what the
  Honk means. Checked, not proved: the Lean of `machine/x64` reproduces the
  recorded hardware runs (`honkic/gate.sh`), and the Lean of `x64::mov_rr`,
  `mov_rm`, `mov_mr`, `alu_rr` and `mov_ri` writes the bytes the Honk
  writes: all 1024 register moves, all 8192 register operations, the
  memory forms for every width, register and base register with nine
  displacements, and constants for every width and register with 24
  values (`gate.sh` here,
  [enc_dump.honk](enc_dump.honk) against [EncDump.lean](EncDump.lean)).
* `machine/x64`: that the model is the processor (its own evidence gate).
* The statements: `movSpec`, `onlyCode` and `moved` in `MovRR.lean`,
  `Takes` and `immed` in `MovImm.lean`, and their like in each file are
  the claims, and are short enough to read.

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

A function that calls itself (`x64::mov_ri`) is, in honkic's Lean, a
recursion on the depth left, and is unfolded as deep as it goes
(`MovImm.lean`); it must not be given to `simp`, which would unfold it
without end.

To add an instruction: have honkic write its encoder (`--root` in
`gate.sh`), state what `exec_insn` of its decoded window gives in the
model's own words, prove it by `kernel_rfl` over its finite operands,
join it with `step_decoded`, and add mutations of its encoder to
`gate.sh` that must fail.

## Running

`bash verify/proved/gate.sh` (needs `lean` 4.33, a built `honk0` and a `honkc`; about
90 minutes with mutations one at a time, each taking up to 7.7 GB; `JOBS`
sets how many at once): the proofs, 29,184 encodings compared, and
mutations that must each make Lean report an error in the proof file the
gate names for it, not merely fail: fifteen miscompiles in the encoder's source, fourteen wrong
models, two mistranslating `honkic`s, and three wrong statements.
