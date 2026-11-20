# honki takes no excl use from a callee's row alone

`docs/design/03.7-capability-instances.md` (Rows): "A call is an excl use
of whatever its callee's row takes exclusively." With `Buf`, `Own` and `H`
as in `tests/errors_tc/shrink_class_copy_global.honk` and `hs` holding
`H { s: Buf::data()[..] }`, honki accepts `fn g() / { excl(data) Buf } { }`
then `g(); print(f"{hs[0].s}");`, and likewise `fn g<B: Buf>() / {
excl(data) B } { }` with `g<Buf>()`. `honki/check/capstate.honk`
(`fn_states`) derives a call's shrinks from the `Cap::m()` calls its body
makes, not from its row. Needs a reject case at the call; fix: take the
row's `excl` items as the call's excl uses.
