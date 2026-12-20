Quantifier binders in proofs

Run with an existing compiler:
  python3 honkc/proof/testdata/forall_binders/run.py --honkc /absolute/path/to/honkc --out /new/output/directory

A forall's binder ranges over its whole type (proofs §4), so it is a new
variable even where it shadows a parameter: none of the parameter's facts
hold of it. The reject asserts of the binder what holds only of the
parameter; the accepted program asserts what holds of every value.

At a call, a callee's `requires` that is a forall is proved the same way:
its body, of a new variable per binder, from the facts in scope.
One the prover does not prove, such as a disjunction under the binder, needs
the call's `by` evidence.
