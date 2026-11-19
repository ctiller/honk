# honki takes a nested function's append for a view of the array appended

`docs/design/language/03.3-the-array-family.md`: `.append(src)` "appends
elements from an array or slice; elements are copied". The receiver then
holds what `src`'s elements hold, not views of `src`.

In a nested function honki (`honki/check/storesum.honk` `apply_nested`,
`store_from`) records a view of the appended array instead. With `bs:
u8[>..]`, `GS, GS2: const u8[:][>..]` locals of main and `fn later() {
GS2.push(bs[..]); GS.append(GS2[..]); GS2.clear(); }`, the valid
`later(); print(f"{GS[0]}");` is rejected at the call ("it shrinks GS2
while GS is still used"), and so is `GS2.clear()` after `later()`
without the clear inside it. That blocks
`tests/errors_tc/shrink_global_append_global.honk`, which expects the
later `bs.clear()` reported against `GS`; honki stops at the call of
`later` instead.

A fix exists and was held back to land on its own: for `append` of a
captured array or a slice of one, record that array's own stored roots
in the receiver.
