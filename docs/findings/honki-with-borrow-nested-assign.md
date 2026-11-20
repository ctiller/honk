# honki judges only a with region's own whole assignment of a handler-borrowed local

`honki/check/frozen.honk` (`judge_with_assign`) rejects a whole assignment
of a local holding a resizable array in the `with` region of a named
handler borrowing it (`tests/errors_tc/construct_use_format.honk`).
Effects §3.7 (`docs/design/03.7-capability-instances.md`) and language
§9.6 (`docs/design/language/09.6-borrow-rights.md`): a handler parameter's
borrow is live for the region, and "At an excl use, no other borrow whose
target overlaps it ... may be live"; §5.1 makes every shrink, whole
assignment included, an excl use, and its rule 4 counts "an outer struct
whose tail field is the array" as holding into it.

With `handler Sizer(G: u8[>..]&) for Sz { fn size() { G.len } }`, honki
(main and this branch) accepts, in `with Sizer(&G) { ... }`:

* `G.clear();` (prints `0`);
* `fn reset() { G = f"zz"; } reset();` (prints `2`) and `fn reset() {
  G.clear(); } G.append("ab"); reset();` (prints `0`): only the region's
  own statements are looked at.

With `struct S { n: i64, xs: u8[>..] }` and `handler HS(s: S&) for Sz {
fn size() { s.xs.len } }`, honki accepts `st.xs = [];` and
`st.xs.clear();` after `st.xs.append("abc");` in `with HS(&st)` (each
prints `0`), while this branch rejects `st = S { n: 1, xs: [] };` there.
Its review also saw `b.d = ...` accepted inside `with Sizer(&b.d)`, on
main and the branch: a field borrowed by the handler, assigned whole.

`honkc run` rejects the three `G` programs ("shrinking G needs the excl
right (§9.6)") and accepts the two `st.xs` ones, printing `0`.

Fix: judge every excl use of a handler-borrowed local's storage in the
region, including through called nested functions (as `names_var` does
for excl lends to a handler), as a conflict with the borrow. Each
program needs a reject case under `tests/errors_tc/`.
