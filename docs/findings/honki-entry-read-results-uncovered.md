# honki call results that leave out the call's own stores: verdicts no case pins

`honki/check/entryread.honk`: a call's result bound to a local no longer
takes the roots the call itself stores into a local it lends to a
reference parameter `p` (language §9.2: parameters take their roots from
each call site; the result views what the slot held as the call was
made), where the callee reads `p` only as `p[..]`, `p[i]` or `p.len`, each
read before its first `p = v` and none in a loop with one, in a nested
function, a block argument or a defer; has no effect row and no
function-value parameter; has no other parameter holding or referring to
a view; binds the name `p` nowhere else; the argument is a local, no
reference, that no other argument names; and the call runs once with it
(in no loop, block argument, nested function or defer of its
declaration, where an earlier run's store is part of what the local
holds). Pinned only by `swap_out` in
`tests/lifetimes/slice_ref_views.honk`.

Also accepted now, unpinned (needs an ok case): `let n = p.len; let old =
p[0..n]; p = other[..]; return old;`. Still rejected as on main, which
§9.2 accepts (needs an ok case): the read in a loop before the rebind
(`for i in 2 { old = p[0..1]; } p = other[..];`). A callee outside the
form above keeps the call's stores in its result, as on main.

Accepted as on main, which §5.1 rejects (needs a reject case): `fn
twice<{F}>() { F(); F(); }` and `twice() { old = swap_out(s, other); };`,
then `other.clear(); print(f"{old}");`, printing `xy` from the cleared
array (a block argument's body run twice, as
`honki-block-arguments-untraced.md` describes).
