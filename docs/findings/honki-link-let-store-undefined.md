# honki does not judge a link stored from a let holding a link of the same root

`docs/design/language/03.9-relative-references.md`: a self-relative link
points within its own storage root, and loading one yields a plain `T?`
that re-encodes when stored. With
`struct Nest { nodes: Node[..4], links: (Node&<u16>?)[..4] }` and `var t`:

```honk
t.links.push(t.nodes[0]);
let l = t.links[0];
t.links.push(l);
```

`l` points within `t`, so the push is valid. `honki check` stops with "honki
does not define this yet: a relative reference whose location's root honki
does not judge yet" at `l`. Before `link_store` (`honki/check/array.honk`)
was added, honki did not check a pushed link's root at all: it accepted this
program and printed the node, but it also accepted `t.links.push(l)` with
`l` read out of another local's `links`. A struct literal's link field given
such an `l` stops the same way. So does a let initialized `null`:
`tests/storage/relative_store_facts.honk` at 78:22, `heads[1].link .= o;`
after `let o: Head? = null;`. `same_var_link` in
`honki/check/indexing.honk` already follows a let to a link read out of the
same local, and the store check could do the same.
