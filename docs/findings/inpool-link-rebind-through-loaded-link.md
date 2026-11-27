# Rebinding a link of a node reached through a loaded pool-relative link is rejected

Loading a pool-relative reference yields a plain reference rooted exactly
at the pool (§3.9), and a pool member's array lives for its whole `with`
(effects §3.7), so storing such a reference into another pool element
meets the store rule (§9.2). honk0 and honkc both reject it once the node
was itself reached through a loaded link:

```honk
capability Lru { fn nodes() -> Node[>..]&; }
struct Node { key: i32, prev: Node&<u32 in Lru.nodes>?, next: Node&<u32 in Lru.nodes>? }
handler Pool(var nodes: Node[>..]) for Lru { fn nodes() { nodes } }
fn unlink(n: Node&) / { Lru } {
    let p = n.prev;
    let q = n.next;
    if p { p.next .= q; } // a value naming Lru's pool outlives the with that handles Lru
}
fn run() / { Lru } {
    let head: Node& = Lru::nodes().push(Node { key: 1 });
    let f = head.next;
    if f { unlink(f); }
}
```

Both accept `unlink(head)`, the same program with self-relative links
(`Node&<u32>?`, no capability), and
`unlink(Lru::nodes()[Lru::nodes().index_of(f)])`; the error stays when
`unlink` is written inline in `run`. Goose accepts the same LRU shape
(its `bench/goose/lru.goose`, a `reusable` global pool).

The LRU benchmark port re-derives each node from its index before
unlinking it, a subtraction and a bounds check per use that Goose's row
does not pay.

Options: accept the store (a reference loaded from a pool-relative link
has the pool as its exact root whatever the reference it was loaded
through, §9.2's exact roots), or state in
`docs/design/language/03.9-relative-references.md` the rule that rejects
it.

**Craig, 2026-11-27:** "We would want capabilities to be free" — a pool
reached through a capability should cost and restrict no more than
Goose's global `reusable` pool: option (a), accept the store.
honkc now accepts it: a store whose destination root is proved to be in
the pool (`pools_of`, tc_pool_regions.honk) is an element of the pool
and cannot outlive its `with`. The LRU port uses its nodes directly.
Open: honk0 still rejects it, and no acceptance case pins the rule yet.
