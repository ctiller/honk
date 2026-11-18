# Whether an inline handler's pool member may return a captured struct's field

`docs/design/03.7-capability-instances.md` admits as a pool member's array
"a parameter the handler owns or borrows, or a component of a root struct
it owns", and an inline handler "captures locals as a named handler's
parameters are lent". `tests/coverage/eff_pool_member_borrowed_root_reject.honk`
rejects a named handler returning a borrowed root struct's field.
`honki/check/instances.honk` (`inline_pool`) takes `with Pool { fn
nodes() { st.items } }`, over a captured (lent) root struct `st`, as a
valid pool member whose pool is `st.items`, and rejects a link into
`st.other` there; read by the text, the member body is the error instead.
No case settles it.

Options: an inline handler's member may name a component of a captured
owner (say so in §3.7), or it may not (an error at the member body, as
for a named handler).
