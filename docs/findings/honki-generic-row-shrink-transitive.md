# honki misses transitive generic-row `excl` shrinks across generic callees (§3.7)

`docs/design/03.7-capability-instances.md` (Rows): "A call is an excl use of
whatever its callee's row takes exclusively".

With `capability Buf { fn data() -> append u8[>..]&; fn wipe() excl(data); }`,
handler `Own(var data: u8[>..])` installed, `hs: H[>..]` holding
`H { s: Buf::data()[..] }`, and:

```honk
fn w<B: Buf>() / { excl(data) B } { B::wipe(); }
fn g<B: Buf>() / { excl(data) B } { w<B>(); }
```

`honki check` accepts `g<Buf>(); print(f"{hs[0].s}");` (whereas the
non-generic equivalent is rejected at `g()`). In `honki/check/capstate.honk`,
`fn_states` follows a call of another function only into non-generic ones found
by name and resolves `B` by the instance `f`'s own type arguments.

Fix: resolve `w<B>`'s instance (or consult the callee's row item directly) in
`honki/check/capstate.honk` (`fn_states`), and add a rejection case under
`tests/errors_tc/`.
