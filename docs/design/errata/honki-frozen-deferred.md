# honki's frozen check exempts every assignment of a deferred local

`honki/check/rebind.honk`'s `frozen` means to exempt a local declared
without a value for its first assignment, but tests only `deferred`:
`var s: u8[]; s = "ab"; s = "cde";` is accepted and prints 3, which honk0
and honkc reject (language §4.4). Fix: exempt only the first assignment.
