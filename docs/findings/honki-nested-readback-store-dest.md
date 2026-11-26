# honki judges a nested store through a captured holder's read-back against the outermost scope

`tests/errors_tc/shrink_global_readback_dest.honk` (nested `fn later() {
let r .= GR.h; r.s = bs[0].name[..]; }`, `GR = HR { h: G }` and `bs`
locals of main) expects `bs.clear()` rejected while `G` is used. honki
rejects the store at 21:39 instead: "storing a reference rooted at bs,
which does not outlive the destination". With `cs.clear()` in place of
`bs.clear()` (valid; it needs an ok case) honki rejects it there too.

`docs/design/language/09.5-writability.md` read-back rule 2: for a local
holder "(and nested functions/blocks capturing it, §7.5, §7.6)" whose
recorded stores target a single root, reads retain that root: `G`. In
the nested body `honki/check/roots.honk` `root` takes the captured `GR`
as static data. At the call, `honki/check/storesum.honk` `apply_nested`
reads `later`'s text (its body may not be checked yet) and lands the
store through `r` in `GR` itself (`nestsum.honk` `local_dest`), not `G`.

Fix needs both: root a captured holder's read-back at its recorded
stores, and record the store through `r` into what `GR` holds at each
call. The first takes away the stop on every path the nested function
is reached by, so the record is needed on each first: `later` called
from a block (`apply() { later(); };`, `blockstore.honk` `bs_nested`
follows captured names only), bound as a type argument
(`apply<later>();`; `nestcall.honk` `nested_effects` follows value
arguments), or the store made through `let q .= r; q.s = ...;` (`q`
resolves to `GR`). honki rejects each today at the store (static root).

Related gap: with a local `let GR = HR { h: G };` in `later` hiding the
captured one, honki accepts the store and `bs.clear()` while `G` is used
(`local_dest` resolves `GR.h` to the caller's `GR` by name). It needs a
reject case under `tests/errors_tc/`, as do the three forms above.
