# Which root a return diagnostic names for a read-back or slot read is unsettled

Two `tests/errors_tc/` cases are rejected by `honki check` at their line
and column, but naming another root than their `message`:

* `param_links_readback.honk`: honki "returning a reference rooted in
  ws"; the case expects `ls`, the parameter's root mapped back at the
  call (a word read through `lines[0].words[0]` and back out of a local).
* `slice_view_recursive.honk`: honki "rooted in buf"; the case expects
  `t`, the slot the back edge passes (`p: const u8[:]&`), whatever slice
  it holds.

Both roots are locals of the same block, so the verdict is the same.
Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`)
lists "slot reads, and read-back of stored references" among the shapes
not yet specified, and §9.5 read-back rule 3
(`docs/design/language/09.5-writability.md`) gives a read through a
reference parameter the parameter's root, inexact, "retaining caller
precision ... when the argument names an unaliased local holder with a
single recorded target root" (`ls` records only `ws`'s view), which
reads either way here.

Options: (a) a read-back or slot read is named by its bound (the
parameter's argument, the slot), as the cases say; (b) by the storage
the records give, as honki does. Then fix honki or the two oracles.
