# Whether a bare generic capability member call can tag-dispatch across instantiations

`docs/design/03-effects-and-lowering.md` §3.1 says a bare member call of a
generic capability "names the instantiation" among those in scope, "the
arguments ranking them as an overload set's candidates are ranked
(language §7.1)". Rule 4 of that ranking
(`docs/design/language/07.1-declarations-and-generics.md`) is tag dispatch
(§8.2), which selects a different overload per variant, not one.

`tests/effects/generic_capability_nested_tag_dispatch.honk` installs
`Echo<Packet.A>` and `Echo<Packet.B>` and calls `Echo::echo(p)` with
`p: Packet`, expecting a dispatch to both instantiations (`7 9`). `honki`
(`honki/check/capdecl.honk`, `cap_by_args`) ranks only by argument match;
neither instantiation takes `Packet`, so it falls back to the innermost and
reports `14:28: error: expected a value of type Packet.B, got Packet`.

Options: (a) a bare member call is an overload set over the instantiations
in scope, so §8.2 dispatch applies across them (the case stands; say so in
§3.1); (b) the call names one instantiation, so dispatch does not apply and
the case is a rejection (say which diagnostic).
