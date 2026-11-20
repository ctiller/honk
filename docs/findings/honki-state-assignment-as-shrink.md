# honki counts re-pointing a handler's slice state as shrinking it

`tests/optimizer/rendered_copies.honk` renders `print(f"{Rig::get()}")`
(103:15), where `Rig::get() -> u8[:] { gs }` returns a copy of the slice
state `gs: u8[:]&`, and the `u8[:]&` format overload calls
`Rig::smash_slices()`, which runs `gs = g[1..];`. Re-pointing a slice
frees nothing: language §5.1
(`docs/design/language/05.1-grow-only-arrays.md`) lists `pop`, `pop_n`,
downward `resize`, `clear` and whole assignment `a = ...` of an array as
shrinks, and the rendered copy views `g` or `h`, which outlive the call.

`honki check` rejects it: "cannot call format, which shrinks Rig.gs: the
interpolated literal runs it in the middle of rendering Rig::get(), which
may refer into Rig.gs (§5.1)". `honki/check/capstate.honk`
(`state_shrunk`) marks a state shrunk by any `=` to it or a part of it,
whatever the type, and `render_states` treats a part rooted at that state
as referring into it.

Fix: count as a shrink only an assignment whose place is (or holds by
value) a resizable array, typed from the handler's parameters. That
alone leaves the case failing: it also passes a call's result to the
`u8[:]&` format overload (126:9, `format(out, Rig::get())`), and honki
rejects that today (`show(out, get(h))`, with `fn show(out: u8[>..]&, p:
u8[:]&)` and `fn get(h: u8[>..]&) -> u8[:]`, gives "expected a value of
type u8[:]&, got u8[:]"). §9.2 (Temporaries) bars views into temporaries
only from `.=` and "mutable reference parameters", and §9.5 specializes
`T&` to the caller's constness; no text says outright that a call's
result binds a `T&` parameter its callee only reads.
