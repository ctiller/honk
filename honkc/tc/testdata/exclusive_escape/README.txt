Exclusive-capture compiler regressions

Run with an already built compiler:
  python3 honkc/tc/testdata/exclusive_escape/run.py --honkc /path/to/honkc --out /tmp/exclusive-escape-results

Captured parameter tests check stores through enclosing lexical frames; the
equal-lifetime positive retains the enclosing declaration's lifetime labels.
Captured alias tests check a direct alias and an alias chain. The local
destination positive bounds the borrow to the nested function's own storage.
Rejections require the relevant exclusive-borrow escape diagnostic.
