# honki does not tag-dispatch bare generic capability member calls

Effects §3.1 (`docs/design/03-effects-and-lowering.md`) specifies that a bare
member call of a generic capability treats the in-scope instantiations as an
overload set ranked by language §7.1, including §8.2 tag dispatch across
distinct variant instantiations.

`tests/effects/generic_capability_nested_tag_dispatch.honk` installs
`Echo<Packet.A>` and `Echo<Packet.B>` and calls `Echo::echo(p)` with
`p: Packet`, expecting `7 9`. `honki/check/capdecl.honk` (`cap_by_args`)
currently picks a single instantiation and rejects with
`expected a value of type Packet.B, got Packet`. Implement §8.2 tag dispatch
across generic capability instantiations in `honki`.
