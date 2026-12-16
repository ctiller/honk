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

## What it refuses

It translates functions over integers, `bool`, structs, enums and arrays,
with assignment, `if`, `match`, `while`, `for`, `assert` and calls. It
refuses everything else. [testdata/](testdata/) holds the cases. It does
not check the program: what `honkc` rejects may still get Lean.

**What its Lean would get wrong.** A value in Lean is a copy, and a
function returns what it changed of its parameters. So it refuses:

* a reference or a slice anywhere but as a parameter: a variable, a result
  or a field of one would be a copy, and a later change would not be seen
  through it. A `const T[:]` result that is only read could be a copy; it is
  refused all the same;
* a parameter `T[:]`, and an assignment through a slice, whose changes
  belong to the caller's array;
* a call that changes an argument which another argument may share, or
  which another's index reads;
* an expression that reads a variable and then calls what changes it, where
  the Lean would read the changed one (language §2.5), an assignment whose
  value or earlier place changes what its place's index reads (§2.5), and a
  change to the array that a `for` is reading (§6.5);
* a constant without a type where its uses must not all be `i64` (§3.1),
  one whose computation leaves its type or `i64`, and one whose value may
  end in a Check.

**What it would take for something else.** Overloads and like-named
declarations, a name of another namespace or with two qualifiers, a local
that hides a declaration it reads, and a name such as `t_1` that it makes
itself.

**What it would leave out.** A function's contract, row or evidence,
evidence on a statement other than `assert`, invariants, and `tracked`. A
theorem about the Lean would say nothing of them.

**What it has no Lean for.** Floats, strings but in an assert's message,
optional types, references with the append or excl right, arrays with a
capacity, atomics, generics, capabilities and handlers, function values and
trailing blocks, methods but `push`, `defer`, `guard`, `loop`,
destructuring, `const for`, patterns other than a variant's name, `if` with
a value in the middle of a block, recursion through a second function, and
`extern`, `export` and `program`.

In Lean a loop of more than 2^40 turns, or a recursion deeper than
`Honk.callDepth`, ends in `Abort.fuel`; in Honk it goes on.

The theorems over its output are in
[verify/proved/](../verify/proved/README.md).
