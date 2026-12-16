# honkic

`honkic` translates Honk library source into Lean 4 (targets §5.1), so
that a proof is about the code itself. It and the Lean it writes are
trusted (targets §5.4); `gate.sh` is what checks them.

```
honkic <out.lean> [--root <name>]... [--namespace <name>] <file.honk>...
honkic <out.lean> <file.honk>... -- <evidence.honk>...
```

A package's files become one Lean module, or with `--root` what the named
declarations need: a declaration it cannot translate is then an error only
if needed. With `--`, a theorem for each case in the evidence files follows
the package. It writes everything asked for or, with the line and the name
of what it does not translate, nothing.

* [main.honk](main.honk): the command line.
* [package.honk](package.honk): the files, read by `honki`'s parser, and
  the declarations in them.
* [translate.honk](translate.honk), [decl.honk](decl.honk),
  [stmt.honk](stmt.honk), [expr.honk](expr.honk),
  [value.honk](value.honk), [constant.honk](constant.honk),
  [types.honk](types.honk), [work.honk](work.honk): how each construct is
  written.
* [evidence.honk](evidence.honk): the theorem of a case.
* [Honk.lean](Honk.lean): Honk's scalars, checks and arrays in Lean.
* [test.honk](test.honk), [testdata/](testdata/): constructs and their
  Lean, and constructs and their refusals.
* [gate.sh](gate.sh), [gate.honk](gate.honk): those cases, and the Lean of
  `machine/x64` run on the recorded hardware cases. `gate.honk` also
  decides for [verify/proved/gate.sh](../verify/proved/gate.sh).

The theorems over its output are in
[verify/proved/](../verify/proved/README.md).
