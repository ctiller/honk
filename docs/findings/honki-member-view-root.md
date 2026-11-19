# honki does not root a member's slice result in its handler's state

Effects §3.7 (`docs/design/03.7-capability-instances.md`): an excl
member's call is an excl use of all of the handler's storage. With
handler `Own(var data: i64[>..<])`, `fn view() -> i64[:] { data[..] }`
and `fn zap() -> i64 excl` clearing `data`,
`let v = Data::view(); Data::zap(); print(f"{v[0]}");` is accepted (it
should be rejected at the zap call), and so is the same with
`let s = S<u8> {};` and `struct S<T> { x: i64 = Data::zap() }` in place
of the zap. `Data::all()[..]` is rejected. `honki/check/capstate.honk`
(`state_into`) does not reach a slice result.

Fix: root a member's slice result in the state it views, with reject
cases of these shapes under `tests/`.
