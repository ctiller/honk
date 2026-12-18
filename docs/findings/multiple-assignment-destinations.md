# When a multiple assignment resolves its destinations

```honk
a[f(1)], a[f(2)] = two();
k, a[k] = two();
```

`docs/design/language/02-lexical-structure.md` (§2.5): "Evaluation order is
left-to-right everywhere", and "Assignment resolves the destination first".
By that text `f(1)` and `f(2)` run before `two()`, and the second line stores
to `a[k]` at the `k` from before the assignment.

honkc and honki do neither. Both call `two()` first, then resolve and store
each destination in turn, so the second line stores to `a[k]` at the `k` just
assigned. (Both resolve a single assignment's destination first.)
`tests/codegen/multi_assign.honk` says the same in a comment, "the targets'
indices are read after the call", which none of its output depends on.

Either §2.5 covers assignments with several destinations, and both
implementations and the comment are to change, or it needs to say that those
resolve after the call, and whether each does before or after the one to its
left is stored.

The order of the stores is not in question: left to right, so `k, l, k = f()`
leaves `f`'s last result in `k`.
