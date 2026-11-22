# honki suite ignores baseline entries for cases it does not judge

`docs/rules/testing.md` specifies that a `tests/baseline/honki.txt` entry for
a case `honki` does not judge (a tool case, helper, out-of-scope thread/extern
case, or proof-phase rejection without `witness` and without `--search`) fails
a full run.

`honki/driver/suite.honk` currently skips unjudged cases (verdict 3) before
checking `tests/baseline/honki.txt`, so stale entries (such as witness-less
proof rejections) are silently ignored. Update `honki/driver/suite.honk` to
report listed-but-unjudged entries as failures in a full run.
