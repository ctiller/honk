# honki misses a whole assignment of a local a handler parameter borrows

Effects §3.7 (`docs/design/03.7-capability-instances.md`): a handler
parameter lent to the handler is live for the whole `with` region;
language §4.4 and §9.6: a whole assignment is an excl use of its place.
`tests/errors_tc/construct_use_format.honk` assigns `G = f"{q}";` inside
`with Sizer(&G)`, where `Q`'s `format` overload performs `Sz::size()`,
whose handler reads `G`, and expects "cannot assign G while Sizer's
borrow of it is live (for the with region)".

Evidence: `honki check` accepts it, and also accepts a plain `G =
f"x";` in the region: `honki/check/` has no rejection of a whole
assignment of a local lent to a handler parameter while its `with` is
live.

Fix: judge a whole assignment (and other excl use) of a local lent to a
handler parameter inside its `with` as a conflict with that borrow.
