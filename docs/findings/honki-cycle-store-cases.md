# honki misses three recursive-cycle store judgments

Language §7.8 (`docs/design/language/07.8-recursion.md`) and §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`) reject these
`tests/errors_tc/` cases where `honki check` does not:

* `cycle_read_through_two_pools` (expects 38:29 "call expr stores a
  reference rooted at c into what its parameter c leads to, which may be
  pa"): accepted. `rest` stores a node read through `c.b` (main's inner
  `pb`) into `c.a` (the outer `pa`). The store summaries
  (`honki/check/storesum.honk`) drop a store from a parameter into what
  the same parameter leads to (`trim_self_mask`,
  `honki/check/nestcall.honk`), and `held_class_store` there judges a
  by-value holder parameter only.
* `cycle_read_through_local` (expects 25:55 "storing a reference rooted
  at left_node, which does not outlive the destination"): rejected first
  at 22:5, "returning a reference rooted in mine". `rest` returns
  `made`, a node pushed into `c.nodes`, yet its return summary
  (`honki/check/retterms.honk`) roots `rest(c, mine)` at `mine`;
  removing the store at 25:55, the call to `expr` in `rest`, or binding
  `made` with `var` leaves that error.
* `cycle_read_through_global` (expects 25:13, "rooted at left_node"):
  rejected first at 21:25, "rooted at nodes". Renaming `expr`'s
  parameter `c`, or main's `c`, gives the expected error: a nested
  body's parameter is read as the caller's variable of its name.

Fix: record a store from what a parameter leads to into what it leads
to, judged at a call by the storages its argument's records name; root a
pushed element returned through a local at the array's parameter; read
a nested body's names by declaration.
