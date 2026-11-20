# honki reports a nested function's own shrink through its reference parameter at the call

Language §3.8 (`docs/design/language/03.8-references.md`), §7.5 and §9.6
("a later shrink of its target in the callee is an error") make a nested
function's store through its reference parameter live in the function
until it returns. Two reject cases expect the shrink reported inside it:

* `tests/errors_tc/slice_ref_store_captured_later.honk`: `set(p: u8[:]&)`
  assigns `p = g[..]`, then clears `g`; expected at `g.clear()` (25:9).
* `slice_ref_store_captured_parent.honk`: `inner()`, nested in nested
  `f(p: u8[:]&)`, assigns `p = b[..]`; `f` clears `b` and prints `s`, the
  slot main's call `f(s)` gives `p`; expected "cannot clear b while s is
  still used" at 23:9 (`s`: call-site roots, §9.2).

honki reports each call ("cannot call set: it shrinks g while p is still
used", 29:5; "cannot call f ...", 27:5). `honki/check/roots.honk` (`reroot`)
records no `p = v` through a reference parameter (only `p.f = v`), so an
uncalled `set` is accepted; and nested bodies are checked after the body
they are written in, so the call is judged first.

Tried (branch `hk6-w3-early`, not landed): recording `p = v` (replacing
earlier records) plus checking such a nested body when its call is about
to be reported, conflict held meanwhile. It passes the first case, but
honki then checks bodies main never reaches: with `let arr: i64[2] = [1,
2]; let z = arr[5];` in `set` it crashes (exit 70,
`honki-constant-index-move-crash.md`), and with `var rr: u8[]&;` it
abstains ("does not define this yet") where main rejects at the call.

Options: check nested bodies before the body they are written in; decide
the call's conflict once the body is checked; or leave to the body a
conflict that comes from the callee's own store through its parameter.
Each changes the first diagnostic of programs with several errors.
Recording `p = v` also newly rejects an uncalled `set` (needs a reject
case).
