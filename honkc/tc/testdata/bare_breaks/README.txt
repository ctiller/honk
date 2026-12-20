Blocks left by a bare break

Run with an existing compiler:
  python3 honkc/tc/testdata/bare_breaks/run.py --honkc /absolute/path/to/honkc --out /new/output/directory

A bare break yields no value, and the breaks of one construct either all
carry a value or none does (language §6.4), so a block a bare break may
leave has no value even when its tail has one. The rejects bind such a
block to an i64; the accepted program uses such blocks as statements, beside a
block whose breaks all carry values.
