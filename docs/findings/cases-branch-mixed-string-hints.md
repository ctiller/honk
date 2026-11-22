# Mixed string literal and interpolated branch tests expect wrong verdict / fix-hint messages

Language §6.4 (`docs/design/language/06.4-control-expressions.md`, rule 1)
specifies that a string literal branch adapts to a companion `f"..."` as
owned `u8[>..]` unless usage demands a slice, while rule 7 joins as a slice
when usage demands one (rejecting a branch temporary).

Two `tests/errors_tc/` cases need updating:
* `tests/errors_tc/branch_mixed_string_owned_hint.honk` (`let text = if n == 0
  { "none" } else { f"count {n}" };`): convert to an ok case (`honki` already
  accepts and prints `count 3`);
* `tests/errors_tc/branch_mixed_string_argument_hint.honk` (`take(if n > 0 {
  f"count {n}" } else { "none" })`): replace the non-contract fix-hint
  `message:` with the temporary-view reason ("does not outlive").
