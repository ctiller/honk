# honki accepts inline handler pool member returning a captured root struct's field

Effects §3.7 (`docs/design/03.7-capability-instances.md`) specifies that, as
in a named handler (`tests/coverage/eff_pool_member_borrowed_root_reject.honk`),
an inline handler's pool member may not return a component of a captured
(borrowed) root struct.

`honki/check/instances.honk` (`inline_pool`) currently accepts
`with Pool { fn nodes() { st.items } }` over a captured root struct `st`. Fix
`honki` to reject it at the member body and add a reject case under
`tests/errors_tc/`.
