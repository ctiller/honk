# honki lets a link read out of a local escape it

`docs/design/language/03.9-relative-references.md`: a self-relative link
points within its own storage root, and loading one yields a plain `T?`.
`honki check` accepts returning one read out of
a local, which dies with the function (`docs/design/language/09.1-outlives-rule.md`):

```honk
struct Node { v: i64 }
struct Nest { nodes: Node[..4], links: (Node&<u16>?)[..4] }
fn f() -> Node&? {
    var t = Nest { nodes: [], links: [] };
    t.nodes.push(Node { v: 1 });
    t.links.push(t.nodes[0]);
    let l = t.links[0];
    return l;
}
```

`honki run` then reads `l.v` through the dangling reference and prints 1.
`return t.links[0];` is accepted the same way; `let l .= t.nodes[0];
return l;` (with `-> Node&`) is rejected "rooted in t". Fix: root a value
loaded from a self-relative link at the storage root it was read out of
when judging where it may be stored or returned (`honki/check/`).
