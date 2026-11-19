# honki misses a store of a reference read back out of a local array, bounded by a parameter's storage

`tests/errors_tc/growshrink_slot_param_bound.honk`: `f(p: Bag&, other:
(Cell&)[>..]&)` pushes `p.r` into a local `loc`, then `loc[0]` into
`other`. By language §9.5 read-back rules 2 and 3
(`docs/design/language/09.5-writability.md`) `loc[0]` is bounded by the
caller's storage behind `p` (main's `bag`, in an inner block), which does
not outlive `other` (main's outer block), so the case expects 23:16
"storing a reference rooted at p, which does not outlive the
destination". `honki check` accepts it.

Fix: let a store summary record that a parameter's stored value was read
back out of a local holding another parameter's views, so the call
judges the argument for that parameter (here `bag`) against the
destination's argument.
