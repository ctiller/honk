# Inferred reference rights after rebinding

`docs/design/language/09.7-inferred-and-declared-rights.md` §9.7 gives an
unqualified reference local its initializer's right, capped at append.
`docs/design/language/09.6-borrow-rights.md` §9.6 limits a borrow of a borrow
to its source right. Neither specifies how an inferred local's right changes,
if at all, when `.=` supplies a weaker right.

`tests/lifetimes/prebind_loop.honk` expects this traversal to compile:

```honk
struct Node { v: i32, next: Node&<u32>? }
// pool is an owned Node[>..].
var cur: Node? = pool[0];
while cur { total += cur.v; cur .= cur.next; }
```

The initializer lends append, but the stored `next` reference declares write.
Keeping the initializer's inferred right fixed rejects the rebind. Treating
write and append as interchangeable for this pointee has no stated exception
in §9.6. `tests/errors_tc/for_binder_read_back_shrink.honk` likewise expects
`got: i64&`, initialized from owned storage, to accept a reference-array
element before rejecting the subsequent owner shrink.

The contract must choose whether inferred mutable locals keep their initial
right (and these cases need to initialize through write slots), infer a common
right across assignments, or change rights with control flow. The latter two
need rules for uses before rebinding and joins/back edges. Explicitly qualified
locals already have exactly their written right under §9.7.
