# honki misses read-back roots in three forms

Language §9.5 read-back rules (`docs/design/language/09.5-writability.md`)
and §3.9 (a link's exact root or pool):

* a handler's state given references into two owned pools and read back
  (rule 6, then rule 2) is taken as pointing into the first
  (`tests/errors_tc/inpool_readback_ambiguous.honk`, accepted);
* a narrowed optional read out of a local holder that a parameter's
  read filled is reported "rooted at n" (the optional itself, as
  `rel_root` in `honki/check/relref.honk` reads it by `owner`), not at
  `pool` (`tests/errors_tc/relative_readback_param_links.honk`); reading
  it by `root` instead accepts both this case and the same program with
  the read made directly, which per-call precision should reject only
  where the caller's links leave `pool`;
* a key `dictionary.each` reads out of `freq` (rule 3) rebinding `best`,
  bound to a view of `text`, is accepted
  (`tests/errors_tc/rebind_callee_read_depth.honk`).

Fix: give each form its candidates per rule 2, 3 and 6 as
`honki/check/roots.honk` does for a local holder, and judge the link or
rebind against all of them.
