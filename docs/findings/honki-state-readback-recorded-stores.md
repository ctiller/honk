# honki takes a read out of a handler's state as pointing into the first pool it was given

`tests/errors_tc/inpool_readback_ambiguous.honk` (listed): `rslots`, an
`Arena` handler's state, is pushed `&Pools::rp()[0]` and
`&Pools::rspare()[0]`; `let n = Pools::rslots()[0]` is then linked into
`Pools::rp()[0].next`. The case expects 28:26 "a relative reference in
Pools.rp must point into Pools.rp"; `honki check` accepts it.

Language §9.5 read-back rule 2 (`docs/design/language/09.5-writability.md`)
"tracks all stores into C; if all recorded stores target a single root,
reads from C retain that root", and rule 6 makes each owned handler
parameter a root of its own. A fix must follow the stores recorded into
the state. A declined fix took every storage in scope that can hold the
pointee as a candidate, whatever was recorded, and so rejected these
programs, which main and `honki run` accept today and which each need an
ok case before a fix lands:

* the same capability with `rslots: (RNode<Pools>&)[>..]`, two nodes
  pushed into `rp` only, `Pools::rslots().push(Pools::rp()[1]);
  Pools::rp()[0].next .= Pools::rslots()[0];` (prints `2`);
* the same with the optional slot and `let n = Pools::rslots()[0];
  assert n by { runtime_check(); };` (prints `2`);
* a local `var mine: Cell[>..]` declared before `with Hold(...)` but never
  pushed, `St::slots().push(St::cells()[0]); Link<St> { to:
  St::slots()[0] }` (prints `1 1`).

Fix: record which state each store into a handler's state names, and
root a read at those records (`honki/check/inpool.honk` `pool_of`).
