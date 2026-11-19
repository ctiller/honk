# A metamorphic baseline entry for no run is never removed

`tests/baseline/metamorphic.txt` says "it only shrinks: an entry that no
longer differs, or whose finding is gone, fails the run", as the commit
adding it does. `honki/tools/metamorphic.py` checks an entry only when its
case is under the run's paths and its transform rewrites it. Added to the
list, each of these left a run at exit 0 that listed
`tests/syntax/lifetime_label_as_name_ok.honk` among its paths:

- `reorder: tests/nonexistent_case.honk docs/findings/honki-callee-checked-after-caller.md`
  (no such case);
- `reorder: tests/syntax/lifetime_label_as_name_ok.honk docs/findings/honki-callee-checked-after-caller.md`
  (one movable declaration: `t_reorder` returns None).

So an entry outlives its case's removal or rewrite, and the list need not
shrink.

Fix: on a run over all of `tests/`, fail on an entry whose case is missing
or that its transform does not rewrite.
