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

* a reference or a slice written anywhere but as a parameter: a variable,
  a result or a field of one would be a copy, and a later change would not
  be seen through it. A `const T[:]` result that is only read could be a copy; it is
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

**What it has no Lean for.** Floats, strings, optional types, references
with the append or excl right, arrays with a capacity, atomics, generics,
capabilities and handlers, function values and trailing blocks, methods but
`push`, `defer`, `guard`, `loop`, destructuring, `const for`, patterns other
than a variant's name, an `if` with a value that is a statement by itself,
recursion through a second function, and `extern`, `export` and `program`.

In Lean a loop of more than 2^40 turns, or a recursion deeper than
`Honk.callDepth`, ends in `Abort.fuel`; in Honk it goes on.

## Known wrong translations

honkic accepts these programs and writes Lean that computes something else.
Until each is fixed, no theorem about a function that does one holds of the
Honk:

* an assignment to `b[i]` whose value is an `if` or a `match` that changes
  `i`: the Lean stores at the changed index, Honk at the one read first
  (language §2.5);
* an `if` or a `match` as an operand, beside a destination wider than its
  type (`let y: i64 = (if c { a } else { b }) + 1` of two `u8`s): the Lean
  computes at the destination's width, Honk at the operands' (§6.2);
* `let b = a` or `var b = a` of an array that can grow, or a struct that
  holds one: Honk binds `b` by reference (§3.8), the Lean copies it;
* a slice passed beside a call that makes its array grow
  (`f(a, grow(a))`): the Lean's slice has the array's later length, Honk's
  the length when it was taken (§2.5);
* a field's default that names a constant a field of the same struct also
  names: the Lean reads the field (§3.2);
* a constant whose name is like those honkic makes for a payload's fields
  (`p_3_x`): the Lean may read the payload;
* `a, b = f()` where a place has an index, or both may be one place: the
  implementations of Honk differ in when they resolve and store them, and
  the Lean follows one order of its own.

The theorems over its output are in
[verify/proved/](../verify/proved/README.md).
