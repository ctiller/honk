# `discharge p;` on a value it cannot discharge

`docs/design/04-proofs-and-lean-kernel.md` §4.1 adds `discharge p;` for a
tracked local or parameter. It does not say what happens when `p` is not
tracked, has already been moved, or has a type with no `discharge requires`
(which `docs/design/language/09.8-linear-resources.md` says gives no
implicit discharge).

Fix: state each case and its phase, with rejection cases.
