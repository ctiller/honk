# honki does not place a capability's state stored without a hook

`honki/check/capstate.honk` (`perform_root`, `state_root`) roots a
perform's result at the handler's own parameter, not at the storage a
`with` gives a reference parameter (effects §3.7,
`docs/design/03.7-capability-instances.md`; language §4.1), and a member
returning a slice (`fn tail() { g[1..] }`) at nothing. With `capability
B { fn bytes() -> u8[>..]&; } handler H(g: u8[>..]&) for B { fn bytes()
{ g } }`, `honki check` accepts, in `main` with `var g` and `var s =
local[..]` (`local` a `u8[>..]`):

* `with H(&g) { s = B::bytes()[1..]; } g.clear(); print(f"{s}");`
* `arr[0] = B::bytes()[1..];` (`arr: u8[:][>..]`), then `g.clear();`
  and `arr[0][0]` read;
* with `handler Store(g: u8[>..]&) for Hooks { fn tail() { g[1..] } }`,
  `with Store(&g) { s = Hooks::tail(); } g.clear(); print(f"{s}");`.

Each keeps a view of `g`'s elements in use after `g.clear()`, which
language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`) rejects.
A format hook's or a called function's store of the same views is
placed at the `with`'s argument (`honki/check/hookapply.honk`
`hook_state_root`); a perform written in place is not.

Fix: root a reference parameter's state at the storage the installing
`with` names, and a slice a member returns at the state it slices; each
program above needs a reject case.
