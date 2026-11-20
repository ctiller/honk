# honki judges a relative link from a reference rebound in a branch by one root

`docs/design/language/09.2-roots-and-depth-check.md` (merged values): a
value "is exact only when every non-null path names the same exact
root"; `docs/design/language/03.9-relative-references.md`: a link points
within its location's root. honki accepts:

```honk
struct Node { key: i32, next: Node&<u32>? }
program main(args: const u8[:][:]) / {} { var poolA: Node[>..] = []; var poolB: Node[>..] = [];
    poolA.push(Node { key: 1 });
    poolB.push(Node { key: 3 });
    var n: Node& = poolA[0];
    if poolB.len > 0 { n .= poolB[0]; }
    poolA[0].next .= n;
}
```

`honki/check/relref.honk` (`rel_root`) reports a holder (a local value
holding references) that a branch or its stores left with two roots, as
`tests/errors_tc/relative_contents_rebound.honk` needs, but not a
reference local such as `n`; the same check on it rejects the program.

Fix: extend it to reference locals, with a rejection case for the
program above.
