# honki rejects a top-level struct naming a capability pool

The example in `docs/design/03.7-capability-instances.md` (also
`docs/design/language/03.11-index-and-bound-types.md`) declares
`struct Node { lo: u32 upto Graph.edges, hi: u32 upto Graph.edges }` at
top level. `honki` rejects that example at 7:28 with `the array of an
index type must be a pool member of a capability`, and likewise
`struct Node { at: u32 in Pool.nodes }` after `capability Pool { fn
nodes() -> append i32[>..]&; }`. A top-level alias `type NodeId = u32 in
Pool.nodes;` and generic `struct Node<G: Pool> { at: u32 in G.nodes }`
are accepted. No case in `tests/` declares such a non-generic struct.

Fix: resolve a non-generic declaration's `Graph.m` against the
capability as `honki/check/instances.honk` (`pool_code`) does in bodies,
and add the §3.7 example as a case.
