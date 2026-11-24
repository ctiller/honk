# `honki` misses capability-state shrinks through inferred-row callers of generic `excl` functions (§3.7)

When `fn w<B: Buf>() / { excl(data) B } { B::wipe(); }` is called from a
function without a written effect row (`fn g<B: Buf>() { w<B>(); }` or
`fn g() { w<Buf>(); }`), `honki check` accepts `g<Buf>()` / `g()` while a slice
into `Buf::data()` is still live. In `honki/check/capstate.honk` (`fn_states`),
`g`'s cloned body has not yet been typechecked when `main` calls `g`, so
`g.nres[k]` is unset and the fallback name loop visits the uninstantiated
template `w` where `targ_inst` returns `-1`.

Fix: resolve the call's capability type arguments in `fn_states` (or instantiate
the callee's row mapping from `c.tyargs`) when traversing inferred-row callers,
and add a rejection case under `tests/errors_tc/`.
