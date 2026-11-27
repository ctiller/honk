Holder-root compiler regressions

Run with an already built compiler:
  python3 honkc/tc/testdata/holder_reset/run.py --honkc /path/to/honkc --out /tmp/holder-reset-results

Six pairs distinguish a function-local referent from a caller-owned referent.
They cover deferred field and whole-value writes after reset, deferred writes
on loop exits and backedges (including callbacks), and root union from a branch
that returns early. Rejections require the local-root return diagnostic;
unrelated errors cannot satisfy the oracle. Positive fixtures retain clean
whole-holder resets across branches, callbacks, and nested loops.

The current implementation conservatively reads monotonic holder roots in a
function containing defer, because deferred flow effects replay definite
assignment but do not replay store invalidation. Ordinary clean resets retain
the existing fast path. Dirty root evidence from an exited branch remains part
of a surviving holder summary, independently of definite assignment/reachability.

Recursive referent probes distinguish the root of an auto-reference from the
referent's own empty holder summary, including a store after an explicit reset.
A reference destination must test the address's roots when recording emptyings.
