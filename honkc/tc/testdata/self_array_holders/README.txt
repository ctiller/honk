Self-array holders across partial grow-only shrinks (§5.1)

Run python3 honkc/tc/testdata/self_array_holders/run.py --honkc PATH.

Pop/PopN/Resize can retain elements in the receiver's prefix, including a
stored interior reference into the same array. Check its actual stores and
liveness, just as other holders. Both prefix-to-tail and tail-to-prefix
stored roots conservatively conflict; no element-range proof is assumed.
Clear and whole overwrite discard the receiver elements. A checked constant
zero Resize discards the receiver elements; zero PopN removes none. External
live references remain checked at Resize zero.

The receiver is checked first, then a Resize/PopN count is checked exactly
once before lifetime judgments. The existing checked-width constant evaluator
classifies zero without rechecking/evaluating source expressions. Named and
compound constants and explicit wrapping casts retain their checked meaning.
Other arguments retain their order; count/fill runtime coverage checks both
exactly-once evaluation and a holder reset made before the operation.
Negative effectful counts create a live retained self-reference; separate
holder reset positives use whole reference-free overwrite (§9.2).

This does not reconstruct operation identity from a normal function's name
or callee summary. Such summaries contain shrink timing/bounds but no
partial-versus-clear tag. External callee-partial observation is unchanged:
it already rejects independently via declared exclusive-lend obligations.
