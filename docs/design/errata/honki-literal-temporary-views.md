# honki lends no view into a literal temporary

Language §9.2 makes struct and array literals temporaries whose views may
be passed to callees, read-only (§9.5), but for `fn rd(r: i64&)` `honki`
rejects `rd(S { a: 3, b: 4 }.a)` and `rd([1, 2][0])` ("a mutable reference
argument must name storage"), lending only paths into a call's result;
`honk0` and `honkc` print 3 and 1, as `honki` did before af038298.
`tests/errors_tc/ref_arg_value_temporary.honk`'s comment states the same
narrowing. Fix: lend paths into every §9.2 temporary; add an ok case.
