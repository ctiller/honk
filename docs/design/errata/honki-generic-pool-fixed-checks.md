# What a capability fixes is not checked in uninstantiated declarations

Effects §3.7 and language §7.7 check what a capability's declaration fixes
about a pool at the type, whether or not a call instantiates it. With
`capability Graph { fn nodes() -> append i32[>..]&; }`, `honki`, `honk0`
and `honkc` accept an uninstantiated `fn bad<G: Graph>(r: i64&<u32 in G.nodes>?)`,
`struct Bad<G: Graph> { r: i64&<u32 in G.nodes>? }` and such a body local;
`honki` rejects the local only once `bad<g>` is called. Fix: check these
facts in uninstantiated generic declarations.
