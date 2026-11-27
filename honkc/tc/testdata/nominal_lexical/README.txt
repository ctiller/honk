Local nominal identity and lexical signature regressions.

python3 honkc/tc/testdata/nominal_lexical/run.py --honkc /absolute/path/to/honkc

The runner checks all nine fixtures against explicit typecheck/diagnostic
oracles, records source/compiler hashes, and fails for an incomplete manifest.
Local structs/enums distinguish inferred enclosing type arguments, including
through another nested function. Repeated arguments of the same type and
explicit generics keep one identity. Unused nested signatures obey enclosing
value-name blockers; explicit global qualification and a nearer generic still
resolve to their intended types. No acceptance or specification file is edited.
