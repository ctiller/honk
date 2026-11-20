# Generic-row shrink verdicts no case pins, and one honki still misses

`docs/design/03.7-capability-instances.md` (Rows): "A call is an excl use
of whatever its callee's row takes exclusively". With `capability Buf {
fn data() -> append u8[>..]&; fn wipe() excl(data); }`, handler `Own(var
data: u8[>..])` installed, and `hs: H[>..]` holding `H { s: Buf::data()[..] }`:

1. `fn g<B: Buf>() / { excl(data) B } { B::wipe(); }`, then `g<Buf>();
   print(f"{hs[0].s}");`: honki rejects at the call ("cannot call g: it
   shrinks Buf.data while hs is still used"), as it does `fn g()` calling
   `Buf::wipe()`. Needs a reject case at the call.
2. The same with the wipe in a nested function, `fn g<B: Buf>() / {
   excl(data) B } { fn inner() / { excl(data) B } { B::wipe(); } inner(); }`:
   honki rejects at the call. Needs a reject case.
3. `fn w<B: Buf>() / { excl(data) B } { B::wipe(); } fn g<B: Buf>() / {
   excl(data) B } { w<B>(); }`, then `g<Buf>(); print(f"{hs[0].s}");`:
   honki accepts, though written without generics (`w()` calling
   `Buf::wipe()`, `g()` calling `w()`) it rejects at the call.
   `honki/check/capstate.honk` (`fn_states`) follows a call of another
   function only into non-generic ones found by name, and resolves `B` by
   the instance f's own type arguments. Needs a reject case and a fix
   (resolve `w<B>`'s instance, or take the callee's row item itself).
