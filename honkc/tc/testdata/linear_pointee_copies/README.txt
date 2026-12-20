Copies of a linear pointee

Run with an existing compiler:
  python3 honkc/tc/testdata/linear_pointee_copies/run.py --honkc /absolute/path/to/honkc --out /new/output/directory

copy(r) copies a copyable pointee (language §3.8), and copy cannot duplicate
a linear value (§9.8), so copying a tracked value through an address or a
reference parameter is rejected. The accepted program copies a plain struct
both ways and only reads a tracked value through a reference.
