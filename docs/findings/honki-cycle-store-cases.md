# honki misses a recursive-cycle store judgment

Language §7.8 (`docs/design/language/07.8-recursion.md`) and §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`) reject this
`tests/errors_tc/` case where `honki check` does not:

* `cycle_read_through_local` (expects 25:55 "storing a reference rooted
  at left_node, which does not outlive the destination"): rejected first
  at 22:5, "returning a reference rooted in mine". `rest` returns
  `made`, a node pushed into `c.nodes`, yet its return summary
  (`honki/check/retterms.honk`) roots `rest(c, mine)` at `mine`;
  removing the store at 25:55, the call to `expr` in `rest`, or binding
  `made` with `var` leaves that error.

Fix: root a pushed element returned through a local at the array's
parameter.
