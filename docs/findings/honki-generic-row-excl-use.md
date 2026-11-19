# honki misses a generic callee's `excl(p) B` row item as an excl use

`docs/design/03.7-capability-instances.md`: a call of a function whose
row takes an instance's storage `excl` is an excl use of it.
`tests/errors_tc/shrink_class_copy_global.honk` calls `g<Buf>(hs[..])`,
`fn g<B: Buf>(hs: H[:]) / { excl(data) B, Stdio }` clearing `Buf.data`
through `B::wipe()`, while `hs` views `Buf.data`; it expects the call
rejected (28:5). honki accepts it. Written without the generic (`fn
g(hs: H[:]) / { excl(data) Buf, Stdio }`, `Buf::wipe()`), honki rejects
it at the call as the case expects.

`honki/check/capstate.honk` (`fn_states`) finds a callee's shrinks of
instance state from its body's `Cap::m()` calls, by capability name;
`B::wipe()` names the generic parameter, so none is found. Options: map
`B` to the call's type argument there, or take the row item `excl(data)
B` itself as the call's excl use of `Buf.data`.
