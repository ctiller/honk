# `honki` does not judge a capability member's shrink against other handler parameters

`docs/design/03.7-capability-instances.md` (§3.7, exclusive members)
requires that a shrink of instance storage another parameter of the same
handler may view be rejected at the shrink in the member's body,
whichever members the region calls.

`tests/errors_tc/instance_self_view_shrink.honk`,
`tests/errors_tc/instance_view_shrink_no_call.honk`, and
`tests/errors_tc/instance_view_shrink_uncalled.honk` pin this rule (at
`bs.pop()` with `"cannot pop St.bs"`). `honki` currently accepts all
three (`honki/check/capstate.honk` records only what each member shrinks
and returns, without matching views stored into another handler
parameter `v`).

Fix: implement the §3.7 handler-parameter shrink check in
`honki/check/capstate.honk` and remove all three cases from
`tests/baseline/honki.txt`.
