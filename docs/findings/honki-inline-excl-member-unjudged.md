# honki does not judge an inline handler's excl member calls

`docs/design/03.7-capability-instances.md`: an inline handler's capture
"whose target a member shrinks is lent `excl`", so it is the handler's own
storage, and "a call of an `excl` member is an excl use ... of all of the
handler's own storage: no borrow into them ... may be live at the call".
With `capability Pools { fn nodes() -> append i64[>..]&; fn edges() ->
append i64[>..]&; fn reset() excl; fn wipe() excl; }`, locals `nodes`,
`edges: i64[>..]`, and `with Pools { fn nodes() { nodes } fn edges() {
edges } fn reset() { nodes.clear(); } fn wipe() { edges.clear(); } } {
Pools::edges().push(2); let r .= Pools::edges()[0]; Pools::reset();
print(f"{r}"); }`, honki accepts and `honki run` prints `2`. It also
accepts `reset() { edges.clear(); }`, where the call frees what `r` reads.
`honki/check/capstate.honk` (`member_state`) records members' shrinks and
own storage for named handlers only.

Fix: for an inline handler, own storage is the captures some member
shrinks; judge an excl member's call against it as for a named handler.
Needs reject cases under `tests/`.
