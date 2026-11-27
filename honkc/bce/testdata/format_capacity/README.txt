Limited-format capacity compiler regressions

Run with an already built compiler:
  python3 honkc/bce/testdata/format_capacity/run.py --honkc /path/to/honkc --out /tmp/format-capacity-results

The cases distinguish insufficient/unknown capacity from proved room for literal
text, multiple rendered literals, method notation, and an unlimited builder.
Rejects must report the retained check in verified(abortfree); unrelated type
errors do not pass. Literal output sizing declines user hooks and dynamic values.
