# A non-recursive function's negative measure is recorded as a false obligation

`docs/design/language/07.8-recursion.md` says a function that cannot
re-enter its cycle "satisfies its clause trivially", and
`tests/proofs/total_nonrecursive_decreases_ok.honk` accepts `half(-8)` with
`decreases n`. The table in `docs/design/05.2-demands-through-honki.md`
records "a function's measure `>= 0` where it is entered" at its
`decreases` with no such exception, and a function meets its contracts
only when every obligation a run records holds. `honki/run/call.honk`
follows the table: `honki run --obs-out t.txt
tests/proofs/total_nonrecursive_decreases_ok.honk` writes
`ob decreases 9:5 entry f n=-8 @m=-8`. The run goes on (the hole is taken only
within a cycle), but the obligation is recorded false. By 05.2's
definition, then, `half` does not meet its contracts, although the case and
§7.8 say it does.

Options:

* 05.2 records the entry measure only for a function in a cycle (and
  honki does the same);
* 05.2 keeps recording it, and §7.8's "trivially" applies to the call
  instance only, so the case's oracle changes;
* the meeting-contracts definition exempts this obligation outside a cycle.
