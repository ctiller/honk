# Instance-storage shrink cases expect "cannot resize" for a pop

`docs/design/03.7-capability-instances.md` (exclusive members): "a shrink
of storage another of its parameters may view is an error at the shrink
in the member's body, whichever members the region calls".
`tests/errors_tc/instance_self_view_shrink.honk`,
`tests/errors_tc/instance_view_shrink_no_call.honk` and
`tests/errors_tc/instance_view_shrink_uncalled.honk` put that error at
`bs.pop()` in `take`, with the message "cannot resize St.bs"; their own
comments say "cannot resize g.bs". The shrink is a pop; honki's shrink
diagnostics name the operation made (`cannot pop`, `cannot clear`,
`honki/check/shrinks.honk` `op_text`).

honki accepts all three: it does not judge a member's shrink against the
handler's other parameters (`honki/check/capstate.honk` records only what
each member shrinks and returns).

Fix: the cases' message becomes "cannot pop St.bs" (or names no
operation); then honki implements the rule, matching a view of `bs`
stored into `v` by any member.
