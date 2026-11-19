# honki's cycle store rule judges the destination's roots, not the value's

`docs/design/language/07.8-recursion.md` (cycle store rule): "a
reference rooted at a local variable of any function in the cycle ...
may never be stored into memory", and forwarded parameters are rooted
outside the cycle. `honki/check/cyclestore.honk` (`cycle_stores`) also
rejects a store of a value rooted outside the cycle when the
destination parameter is not (`dp >= 0 && !ok[dp]`).

`tests/errors_tc/store_inexact_back_edge.honk` stores `pool[0]` (`pool`
forwarded) into `s`, which the back edge passes `q`, maybe a local
`loc`; it expects the store accepted and `arr.clear()` rejected while
`a` is used (30:5). honki rejects the store at 17:12 ("references may
only be passed down, not stored, inside a recursive cycle").
`tests/errors_tc/cycle_threaded_destination.honk` relies on that clause:
a view of `run`'s `text` stored into `d`, which the back edge passes
main's `spare`, is rejected at the store (24:14).

What separates them is §9.2's store rule (`spare` outlives `text`;
`loc` and `a` do not outlive `arr`), which the text does not tie to the
cycle rule. Options: judge each back edge's destination by §9.2's store
rule and drop the clause, recording the store in every destination
(then the case also needs the store traced to `a` through `q`); or
state in §7.8 which rule rejects `cycle_threaded_destination`.
