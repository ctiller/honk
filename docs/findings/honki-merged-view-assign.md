# honki keeps one root of a view assigned from a conditional

`docs/design/language/09.2-roots-and-depth-check.md` (Merged values):
values from `if`/`match` branches "take the union of candidate roots".
`tests/errors_tc/growshrink_slot_rebind_merged.honk` assigns `s = if c {
related[..] } else { y[..] };` (`related` declared outside the block,
`y` inside) and expects `related.clear()` rejected while `s` is used
(30:9, §5.2). honki accepts it, and also with `s` first bound to
`y[..]` alone (`var s = y[..];`), so the miss is the assignment's
merged value: honki judges the clear as if `s` viewed `y` only.

Written `s = related[..];`, the same assignment is rejected at 29:9
("re-binding s with a reference rooted at a different scope depth is
not supported"). See also `docs/findings/honki-relative-root-merged.md`
(two roots at one depth). Fix: record both branches' roots on an
assigned variable, as a `let` of the conditional does.
