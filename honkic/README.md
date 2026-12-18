# honkic

`honkic` translates Honk library source into Lean 4 (targets §5.1), so
that a proof is about the code itself. It and the Lean it writes are
trusted (targets §5.4); `gate.sh` is what checks them.

```
honkic <out.lean> [options] <file.honk>...
honkic <out.lean> [options] <file.honk>... -- <evidence.honk>...
options: [--root <name>]... [--namespace <name>] [--package <dir>] [--stdlib <dir>]
```

A package's files become one Lean module, or with `--root` what the named
declarations need: a declaration it cannot translate is then an error only
if needed. With `--`, a theorem for each case in the evidence files follows
the package. It writes everything asked for or, with the line and the name
of what it does not translate, nothing.

First `honki` checks the files, and honkic refuses what it does not accept
(`honki rejects this:` and honki's message). Those before any `--` are one
program, whose root imports each of them from the directory that holds
them all, or from `--package <dir>`: `honkc`'s files need `honkc/`, whose
modules their imports name; without `--package`, an import of a module of
the package from its root (`import a.b;`, not `import .a.b;`) is refused,
since it would name what the choice of files makes it. Each evidence file
is the root of a program of
its own. honkic must be given every file of its package that such a program
reads, since an import it was not given could change what a name means;
it refuses one that reads another. `--stdlib`: the standard library honki
reads (`stdlib`). An evidence file's name must be a word, and no other's.

* [main.honk](main.honk): the command line.
* [check.honk](check.honk): `honki`'s check of the files.
* [package.honk](package.honk): the files, read by `honki`'s parser, and
  the declarations in them.
* [translate.honk](translate.honk), [decl.honk](decl.honk),
  [stmt.honk](stmt.honk), [expr.honk](expr.honk),
  [value.honk](value.honk), [choice.honk](choice.honk),
  [constant.honk](constant.honk), [types.honk](types.honk),
  [work.honk](work.honk): how each construct is written.
* [evidence.honk](evidence.honk): the theorem of a case.
* [Honk.lean](Honk.lean): Honk's scalars, checks and arrays in Lean.
* [test.honk](test.honk), [testdata/](testdata/): constructs and their
  Lean, constructs and their refusals, and what Lean computes of the first
  beside what honki does ([Values.lean](testdata/Values.lean)).
* [gate.sh](gate.sh), [gate.honk](gate.honk): those cases, and the Lean of
  `machine/x64` run on the recorded hardware cases. `gate.honk` also
  decides for [verify/proved/gate.sh](../verify/proved/gate.sh).

## What it refuses

It translates functions over integers, `bool`, structs, enums and arrays,
with assignment, `if`, `match`, `while`, `for`, `assert` and calls. It
refuses everything else. [testdata/](testdata/) holds the cases.

It translates only what `honki` accepts: `honki`'s check is the guarantee.
Its own refusals of what the cases have shown it would translate though
`honki` rejects it (a value of no fixed size taken from a place without
`copy()`, or assigned whole through a reference, and a field of no fixed
size before the last outside a root struct) are a second line, which its
cases test without the check. A case's `.err` begins with what `honki` says
of its files as one program.

Every name of the source is written `«name»`, so that no word of Lean's is
taken for it and the Lean's names are the source's own. The names honkic
makes have a `'`, which no name of the source has: `«<stem>'<n>»`, a
payload's fields `«<stem>'<n>'<field>»`, `«<f>'rec»` for a function `f`
that calls itself, `depth'`, and an evidence file's `«<file>'<name>»`.

**What its Lean would get wrong.** A value in Lean is a copy, and a function
returns what it changed of its parameters. So it refuses (sections of the
language):

* a reference or a slice written anywhere but as a parameter: a variable, a
  result or a field of one would be a copy, and a later change would not be
  seen through it. A `const T[:]` result that is only read could be a copy;
  it is refused all the same;
* a variable bound to a place that holds an array, or a struct with one, of
  no fixed size: the variable is a reference (§4.1). And a change to a
  `match`'s payload of that kind, or to a `for`'s variable, or to a
  parameter that is neither `var` nor a reference, which the Lean binds
  as it was passed;
* a parameter `T[:]`, and an assignment through a slice, whose changes
  belong to the caller's array;
* a call that changes an argument which another argument may share, whose
  index another reads, or of which another is a slice, whose length is the
  one it was taken with (§2.5); and an `if` or a `match` passed by
  reference;
* an expression that reads a variable and then changes it, where the Lean
  would read the changed one (§2.5); an assignment whose value changes what
  its place's index reads; and a change to the array that a `for` is reading
  (§6.5);
* several results assigned to a place with an index, or to what may be one
  place: honki, honkc and honk0 differ in when they resolve the places;
* a constant without a type where its uses must not all be `i64` (§3.1), in
  one branch of an `if` beside another type (§6.2), one whose computation
  leaves its type or `i64`, and one whose value may end in a Check.

**What it would take for something else.** Overloads and like-named
declarations, a name of another namespace, with two qualifiers, through an
import's alias or in a namespace inside another, a local that hides a
declaration it reads, a field's default that names what a field is named, a
name the Lean uses itself (`Honk`, `Array`, `Vector`, `Bool`, `Unit`, `Nat`,
`DecidableEq`, `Repr`, `Inhabited`, `default`, `throw`, `pure`), a
declaration named as Lean names a derived instance (`instReprT`,
`instDecidableEqT`, `instInhabitedT`), and a field or a variant named as
Lean names a part of its type (`mk`, `rec`, `casesOn`, `ctorElim` and the
like). Those lists are Lean 4's of today's toolchain; another may add to
them.

**What it would leave out.** A function's contract, row or evidence, its
demand's, an `assert` without `by { runtime_check(); }`, evidence on any
other statement, invariants, and `tracked`. A theorem about the Lean would
say nothing of them.

**What it has no Lean for.** Floats, strings, optional types, references
with the append or excl right, arrays with a capacity, atomics, generics,
capabilities and handlers, function values and trailing blocks, methods but
`push`, `defer`, `guard`, `loop`, destructuring, `const for`, patterns other
than a variant's name, an `if` with a value that is a statement by itself,
recursion through a second function, and `extern`, `export` and `program`.

Generics are refused wherever they occur, so comparisons of its Lean with
`honki` on sampled functions have never covered one.

In Lean a loop of more than 2^40 turns, or a recursion deeper than
`Honk.callDepth`, ends in `Abort.fuel`; in Honk it goes on.

The theorems over its output are in
[verify/proved/](../verify/proved/README.md).
