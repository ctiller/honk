# Where an entry point's default leaves a capability unhandled

`docs/design/03.6-entry-points.md` §3.6: a default body's effects "join the
entry point's row", and an entry point that leaves unhandled a member with
no default is an error. Two cases place that error differently:

* `tests/effects/default_row_reject.honk` reports it at the entry point
  (`main`, 17:9: "entry point main installs the default of Log::emit,
  which uses Stdio, and its row does not name Stdio").
* `tests/coverage/eff_default_body_no_default_reject.honk` reports it at
  the effect inside the default body (`Mine::x()` in `Greet::hi`, 17:37:
  "unhandled capability Mine").

The specification names no position, and the first case's message lacks
"unhandled capability". `honki` follows the first and fails the second.
Choose one convention (the entry point that installs the default, or the
use inside the default body) and align both cases' coordinates and
messages with it.
