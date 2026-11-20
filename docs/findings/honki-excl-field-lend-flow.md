# honki judges an excl field lend by statement order, not control flow

Language §4.4 (`docs/design/language/04.4-assignability.md`)
forbids a whole assignment's right-hand side from reading the array being
assigned; §9.6 (`docs/design/language/09.6-borrow-rights.md`) keeps an
excl lend live until the holder is rebound. With `D { n: i64, r: excl
u8[>..<]&, own: u8[>..<] }`, honki (main too):
1. accepts a loop whose `if i == 1 { d.r .= excl d.own; break; }` is
   followed by `d.r = twice(d.own);`, and `honki run` prints 6; the same
   with the lend before the loop is rejected. Needs a reject case.
2. rejects `d.r .= excl d.own; d.r .= excl z; d.r = twice(d.own);` at the
   `d.own` use ("d.own may refer to d.r (§4.4)"), though the rebind ended
   the lend (§9.6), and `tests/lifetimes/assign_through_ref_field.honk`'s
   prose accepts reading a same-type array whose record shows the field
   refers elsewhere. With `if c { d.r .= excl d.own; return; }` before
   the assignment, honki now words it "it is lent exclusively to d.r"
   (`field_lend` in `honki/check/wholeassign.honk` takes the last
   statement naming the local), where no lend is live. Needs an ok case.
