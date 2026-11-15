# honki jumps time_ns by clock_ns's distance

Targets §5.5 advances both clocks to the earliest deadline when only timed
waits remain; `honki` moves `time_ns` by `clock_ns`'s jump instead: with
`time_ns` at 5 and `clock_ns` at 1, `qget<i64>(1)` leaves them at 1000006 and
1000002. Fix: say both clocks advance by the amount that brings `clock_ns`
there, or set `time_ns` to that time.
