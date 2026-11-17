# Optimizer case expects stale integer checksums

`tests/optimizer/optimize.honk` expects `-87`, `-490`, `7428`, `607`,
and `607` at stdout lines 70, 72, 74, 75, and 76.

Evaluating its loops using half-open ranges from
`docs/design/language/06.5-for.md` and truncating division and remainder
from `docs/design/language/06.2-integer-semantics.md` gives:

* `ih_rare(-4) = -65`, with its initial `t = 0`.
* `ih_early(300) = -29`, with its initial `t = 1`.
* `il_big(7) + il_big(-3) + il_big(250) = 216 - 63 + 445 = 598`.
  `il_plain` has the same body and initial value.
* For `k = 0..6` inclusive, `ih_key` gives
  `[10,-129,18,66,18,-125,26]` and `ih_front` gives
  `[126,655,1502,183,130,659,1506]`. The overlapping loops weight each
  by `[1,2,3,4,3,2,1]`, yielding `-100 + 9888 = 9788`.

Correct those five stdout entries and their matching source comments.
