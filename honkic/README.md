# honkic

`honkic` translates Honk library source into Lean 4 (targets §5.1), so
that a proof is about the code itself. It and the Lean it writes are
trusted (targets §5.4); `gate.sh` is what checks them.

* [honkic.py](honkic.py): a package's files to one Lean file.
* [parse.py](parse.py), [exprs.py](exprs.py), [htypes.py](htypes.py): the
  subset it reads, and how each construct is written.
* [Honk.lean](Honk.lean): Honk's scalars, checks and arrays in Lean.
* [evidence.py](evidence.py), [gate.sh](gate.sh): the Lean of
  `machine/x64` run on the recorded hardware cases.
