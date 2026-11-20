# machine: interpreters for x86-64 and aarch64

Owner direction (2026-11-20): write an interpreter for x86-64 and aarch64,
fuzz it to validate it, then prove that the lowering is a refinement.
Undefined pieces of the architecture come from a tape, and the models are
the trusted base of a verified lowering.

## What a model is

Each model is an executable semantics of the instructions, written in Honk,
in abstract-state-machine style:

* The **state** is a record: the registers, the flags, the program counter,
  the vector/FP registers, and memory as a map from addresses to bytes.
* There is one **rule per instruction**, decoded from its encoding. A rule
  reads the state and writes its updates. Each rule is written to be read
  side by side with the vendor pseudocode it follows (Intel SDM / AMD APM
  Vol. 3; Arm ARM, A64), and cites the section.

A model imports only the standard library and nothing of honkc. That keeps
it reviewable as a trusted base, the way `honki` "depends on no compiler"
(targets §5.1). It is written in the subset `honkic` accepts: its state is
threaded by reference, and each step spends fuel from a counter (targets
§5.1). So a model can go to Lean next to `honki`.

They live outside `honkc` because they are useful on their own: as
oracles for any tool that emits or analyses machine code, as the machines
`honki`-style checkers run compiled code on, and as the trusted base of
honkc's verified lowering.

These are not the existing `honkc/be/a64/sim*.honk` simulator. That one is fast
and serves `--backend a64`; it is not a specification. Keeping the two
apart also gives each an independent oracle to check against.

## The tape

Wherever the architecture leaves a result open, the model draws it from a
**tape** of `u64` choices, as in proofs §4.5: `draw(bound)` takes the next
choice below `bound`, and gives 0 once the tape is spent. Places that draw:

* flags the manual leaves undefined (e.g. AF after logic ops; OF after
  multi-bit shifts and rotates; flags after MUL, BSF/BSR, ...);
* UNKNOWN and CONSTRAINED UNPREDICTABLE results (Arm);
* the contents of memory nothing has written;
* NaN payloads where the architecture permits a choice;
* the results of system calls and other environment input.

A run is a function of the program, its initial state and its tape. A
program's **behaviours** are the outcomes `{ run(p, t) | t }`: its
output trace, then its exit status or fault.

## Validation by fuzzing

The fuzzer writes a random program, then shows that **some tape** makes the
model's outcome the right one:

* **Model against hardware, x86-64, on this machine.** A random instruction
  sequence (from a generator driven by its own tape, proofs §4.5) runs
  natively in a harness that dumps the final registers, flags and touched
  memory. The check is that some tape t gives `model(p, t) = hardware(p)`.
  Finding t is a search: each draw's domain is small (a flag bit, a byte),
  so the checker builds the witness tape draw by draw, backtracking where a
  choice turns out wrong, or lets the draws stay symbolic until the end
  state fixes them. If no tape fits, that is a bug in the model (or the
  harness), and the shrunk program is the report.
* **aarch64.** This machine has no aarch64 hardware and no `qemu-aarch64`.
  The model is checked against the Arm ARM's pseudocode, against the
  `honkc/be/a64` simulator (an independent implementation), and against
  `llvm-mc`'s decoding of every encoding it accepts. The hardware check
  comes when a device or qemu is available.
* **Lowering against `honki`, later.** For a random Honk program q and a
  sampled machine tape `t_m`, some `honki` tape `t_h` must give the same
  outcome: `outcome(model, lower(q), t_m) = outcome(honki, q, t_h)`. One
  tape that works shows the compiled code *can* behave correctly.
  Refinement needs that for *every* machine tape, which is why the fuzzer
  samples many `t_m` and searches for a matching `t_h` for each.

## Evidence: fuzz cases checked in and proved

The fuzz cases the campaign keeps are checked in as evidence, in
`machine/<arch>/evidence/<id>.honk`. That covers every instruction form at
least once, every undefined-result case, the faults, and every shrunk
regression. Each file holds:

* the program's bytes;
* its initial state;
* the observed final state: the CPU's on this machine for x86-64, and for
  now the `honkc/be/a64` simulator's for aarch64;
* a `proof` that a tape exists, proved with the witness the fuzzer found:

```honk
proof case_0042() exists t: u64[], x64m::run(CODE, INIT, t, FUEL) == OBSERVED
    by { use [1, 0, 1]; };
```

So the model takes its tape as data and has no capabilities. Proofs may
call executable functions with their `honki` meaning (proofs §4.1), and
`use e;` proves `exists` (proofs §4.1). What is left after `use` is a
closed obligation, which honkc's automation decides by evaluating it. Each
case is then a checked theorem about the model rather than a log line.
Rerunning the fuzzer against the CPU regenerates the observations and
checks them again.

## Toward the refinement proof

The statement: for every program the checker accepts, every machine tape
and every machine outcome, there is a `honki` tape giving that outcome in
`honki` (targets §5.1, §5.3; "unless a `sorry` or `fuzz` fact was false").

* The proof goes per level, following honkc's pipeline: AST to IR
  (`honkc/be/lower`), IR to IR (`be/opt`), IR to VCode (isel), VCode to
  machine code (`be/ra`, emit), and machine code under the model. Each level gets a simulation
  relation, and the levels compose.
* The IR interpreter (`honkc/be/ir`) is the middle semantics. It already runs the
  whole acceptance suite.
* Translation validation comes first: a validator per compilation that is
  proved once, as `be/opt`'s validators and `be/ra`'s checker are today.
  Passes proved outright come later.
* The proofs live in Lean, over the `honkic` translations of `honki`, the IR
  interpreter and these models.

## Layout

* `machine/x64/`: the x86-64 model (namespace `x64m`); its decoder, its
  rules by group, and its hardware fuzz harness.
* `machine/a64/`: the aarch64 model (namespace `a64m`).
* `machine/tape.honk`: the shared tape, its witness search and its
  shrinking.

Like `honki`, nothing here imports `honkc`; `honkc` may import these.
