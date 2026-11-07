# Errata

Known defects in this design and in the acceptance cases (`tests/`) that a
review found and let land ([review.md](../rules/review.md#the-verdict)).
Each entry names where the defect is, what is wrong, and the evidence (the
statement or case it contradicts, or the program that shows it), and the
fix when one is known. A case or passage listed here is not evidence for
its claim until the entry is gone. A change that fixes an erratum deletes
its entry, and its review checks the fix.

## Design

* §14.1: `usestmt` is defined but `stmt` does not list it, so the grammar
  never reaches the `use` statement §4.1 and the `use` note describe. Fix:
  list it in `stmt`, reached only inside a `by` block.
* §4.5: "(§7.5)" and "resizable arrays, §3.3" mean language sections but
  read as design numbering. Fix: "language §7.5", "language §3.3".
* §4.4: says both demands on `gen` are "stated over its choice tape in
  §4.5", but §4.5 states a parameterized, non-`Fuzz` generator's demands over
  its parameters, and a total mutator's retraction comes from the mutator.
  Fix: "stated in §4.5".
* §4.5: `Arbitrary` of a type with no values (an empty enum, as in
  `tests/typing/const_for_arm_tails.honk`) is not covered. Fix: a type with
  no values discards.
* §4.5: a generator's parameters are drawn with `Arbitrary`, which takes no
  references or slices, so `fuzz(mutate_bytes)` (a slice parameter) is
  unspecified. Fix: extend the pointee rule to generator parameters.

* Tools §7.1 `run`: the inputs list, "writes only the files the table
  names", and byte-identical standard output ignore the program's own
  effects (effects §3.5: a program printing the clock or writing a file
  differs between runs and leaves the file). Fix: exclude the program's own
  effects and output from these claims for `run`.
* Tools §7.1 `check` and §7.6: "a demand file alone" decides whether the
  summary line is printed, but proofs §4.4 defines a demand file by its
  role, not by anything in the file. Fix: a syntactic trigger, or always
  print the line.
* Tools §7.1 `build --lib -o x.c`: whether `.c` means C99 library source is
  stated only for programs.
* Tools §7.4 `honk/obligations` returns "§7.5's JSON form", which is a
  sequence of lines; an LSP result is one value, and its shape is unstated.
* Tools §7.1 and §7.5: whether `obligations` and `check` list imported
  modules' (and the standard library's) obligations, and whether several
  files form one closed world (language §11.1), is unstated; so is the
  directory of `generate-fuzzers`' default `fuzz_main.honk`.
* Tools §7.6 against §7.1: `honk0` always runs as `--admit`, yet a tool case
  in its subset may expect `check` to reject an unproved obligation, which
  `honk0` can never pass; and `honkc test --admit` on a `phase: "proof"`
  rejection is unspecified (skip or fail).
* Tools §7.1 `build <file>`: the default output is the input itself when it
  has no `.honk` suffix and sits in the working directory.

## Cases

* `tests/globals/global_init_effect_reject.honk`: its comment says every
  capability a function the initializer calls uses must be handled by a
  `with` inside it, but §11.1 excepts `Check` and `Abort` (an initializer
  calling `fn pick(i: i64) -> i64 / {} { let a: i64[3] = [7, 8, 9]; a[i] }`
  leaves `Check` unhandled and is valid). The oracle still follows. Fix: add
  "other than `Check` and `Abort`" to the comment.
