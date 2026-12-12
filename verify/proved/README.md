# Proved over the code

Theorems in Lean 4 about the functions themselves: `honkic`
([../../honkic/](../../honkic/README.md)) writes the Honk source of a pass
and of the machine model as Lean definitions, and the files here state and
prove claims over those definitions. Nothing here restates a pass or the
model; [gate.sh](gate.sh) fails when a miscompile is put into the pass.

## What is proved

| Theorem | Says | Over |
|---|---|---|
| `Proofs.mov_rr_moves` ([MovRR.lean](MovRR.lean)) | for every width of a general register (8, 16, 32, 64 bits), every pair of the 16 registers and every machine state: `x64::mov_rr` encodes the move, and one `x64m::step` of a machine holding those bytes leaves the destination with the moved value (`movSpec`), passes the instruction, and changes nothing else | `x64::mov_rr` and what it calls (`honkc/be/x64/x64_enc.honk`, `x64.honk`); `x64m::step` and what it calls (`machine/x64/`) |

Its limits: the machine holds the instruction alone, at `CODE_BASE`
(`onlyCode`), so the theorem does not yet speak of an instruction inside a
function's code. It rests on Lean's axioms `propext` and `Quot.sound`.

## What is trusted

* Lean's kernel.
* `honkic` and `honkic/Honk.lean`: that the Lean definitions mean what the
  Honk means. Checked, not proved: the Lean of `machine/x64` reproduces the
  recorded hardware runs (`honkic/gate.sh`), and the Lean of `x64::mov_rr`
  writes the bytes the Honk writes for all 1024 moves (`gate.sh` here,
  [enc_dump.honk](enc_dump.honk) against [EncDump.lean](EncDump.lean)).
* `machine/x64`: that the model is the processor (its own evidence gate).
* The statement: `movSpec`, `onlyCode` and `moved` in `MovRR.lean` are the
  claim, and are short enough to read.

## How the proofs work

`kernel_rfl` ([Kernel.lean](Kernel.lean)) closes `a = b` by having Lean's
kernel run both sides. The instruction's bytes are known, so the kernel
runs the encoder, the decoder and the executor on them; what the registers
hold is not, and is carried along as it is, so one run speaks for every
state. The claim is split into its cases by width and register (`fin16`),
1024 runs, about 40 seconds. Where the model computes a value in other
words than the statement's (`movModel` and `movSpec`), a lemma about bit
vectors joins them.

Lean's `simp` does not get through the decoder (2,000,000 steps without
ending, measured); the kernel takes a fraction of a second.

## Running

`bash verify/proved/gate.sh` (needs `lean` 4.33 and a built `honk0`; about
8 minutes): the proofs, the 1024 encodings compared, and mutations that
must each fail: four miscompiles in the encoder's source, a wrong model, a
mistranslating `honkic`, and a weaker statement.
