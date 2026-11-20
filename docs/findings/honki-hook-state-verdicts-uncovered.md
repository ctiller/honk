# Verdicts of honki's capability-state store rules that no case pins

`honki/check/hookstore.honk` and `hookapply.honk` place a capability's
state a function or format overload stores through a parameter, and
`print` no longer renders its literal through a `u8[:]&` overload.
With `B`, `H` and the re-pointing `format` of
`tests/errors_tc/format_slice_ref_var_store.honk`, `s` a view of an
inner block's local, inside `with H(&g)`, `honki check` now:

* rejects, where main accepts: `f(s)` with `fn f(p: u8[:]&) /{B}
  { p = B::bytes()[1..]; }` ("storing a slice rooted at g into s through
  f's parameter p", §9.2), and `f(arr[0])` or `f(s.f)` then `g.clear()`
  ("cannot clear g while arr is still used", §5.1); a for binder, match
  binder or `const` slice's element rendered by `format(out, f"{x}")`
  (at the overload's write, §6.5, §8, §9.5);
* rejects with those messages where main stopped at the overload's write
  ("non-writable provenance"): `format(o, s)`, `format(out, st)` of a
  struct holding `s`, `show2(s)` passing on to `fn show(r: u8[:]&)
  { print(f"{r}"); }`, `show(arr[..])` with `fn show(v: u8[:][:])`, an
  overload calling `put(p)` that stores, a member returning `g[1..]`,
  and `print(f"{B::slot()}")`, `slot` returning a handler's `&s`;
* reports "does not define this yet" where main stopped there too: a
  state the handler keeps (`handler Own(var g: …)`), an instance a caller
  installs, a value through a local (`let q = B::bytes()[1..]; p = q;`),
  a slot another call's result names;
* accepts, where main stopped there, `print(f"{s}")` (or `B::slot()`
  naming `s`) with `s` and `g` at one depth, `g` not shrunk (§9.2).

Each needs a case: a reject case for each rejection, an ok case for the
last.
