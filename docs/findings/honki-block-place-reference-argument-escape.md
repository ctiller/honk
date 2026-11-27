# honki accepts binding a local reference through a call borrowing a dead block local

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Branch values) bars a block's value from naming storage owned by that
block when borrowed as a reference outside the block. Returning such a
block directly (`tests/errors_tc/return_call_ref_result_block_reject.honk`)
or returning `keep_ref({ var mine = ...; pick_second(c, mine) })` from a
function is rejected, because the block root has depth `>= 1`. However,
when the same call is bound to a local reference in the enclosing
function, `honki check` accepts it:

```honk
import os;
struct Node { v: i64 }
fn pick_second(c: Node[>..]&, l: Node&) -> Node& { return l; }
fn keep_ref(x: Node&) -> Node& { return x; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var xs: Node[>..] = [Node { v: 42 }];
    let r: Node& = keep_ref({
        var mine = Node { v: 7 };
        pick_second(xs, mine)
    });
    print(f"{r.v}");
}
```

`honki/check/places.honk` (`is_place`) treats the `Block` expression as
a place because its tail is a place, so `keep_ref`'s `Node&` parameter
borrows it without consulting `Prog.blkown` (`honki/check/leafroot.honk`).
When `call_roots` (`honki/check/retroots.honk`) then computes the root
of `keep_ref(...)` for `let r: Node&`, `owner()` (`honki/check/roots.honk`)
has no `Block` arm and falls through to `Root { depth: g.depth, name: -1 }`,
giving `main`'s depth (`1`) instead of `mine`'s inner block depth (`2`).

Fix: reject a `Block` argument whose `Prog.blkown` record names a dead
block-local owner when borrowed for a `TK.Ref` parameter (matching
`TK.Opt` branch checks in `honki/check/leafroot.honk`), have `owner()`
in `honki/check/roots.honk` consult `branch_deepest_owner` / `Prog.blkown`
on `Block` nodes, and add a rejection case alongside
`tests/errors_tc/return_call_ref_result_block_reject.honk`.
