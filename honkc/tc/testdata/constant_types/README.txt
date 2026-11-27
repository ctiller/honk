Checked numeric constant metadata

Run with a built compiler:
  python3 honkc/tc/testdata/constant_types/run.py --honkc /path/to/honkc --out /tmp/constant-types

The positive fixture requires typed local and global complements to evaluate at
u8 width before shifting, and a computed local constant to remain usable as an
array extent. Rejections distinguish knowing an integer value from permitting
ordinary reads to adapt to a new type: explicit casts, arithmetic with typed
operands, index types, and signed/unsigned comparisons retain checked types.
