# honki takes a repeated nested append for a view of the array appended

`docs/design/language/03.3-the-array-family.md`: `.append(src)` "appends
elements from an array or slice; elements are copied". The receiver then
holds what `src`'s elements hold, not views of `src`.

honki (`honki/check/nestsum.honk` `append_contents`) records that copy
only for an append that runs once, where written: a nested function
called directly by a top-level function or program, outside any loop,
`defer` (§6.6), `with` or block literal, its body free of loops,
blocks, function values, `defer`, `with`, declarations and calls of
nested functions. Otherwise it records a view of the appended array, as
before. With `bs: B[>..]`, `GS, GS2: const u8[:][>..]`
locals of main and `fn later() { GS2.push(bs[0].name[..]);
GS.append(GS2[..]); GS2.clear(); }`, the valid `while i < 2 { later();
i++; } print(f"{GS[0]}");` is rejected at the call ("it shrinks GS2
while GS is still used"). Fix: judge what a later pass copies (the
loop's state joined until it stops changing) before dropping the view.

Not seen at all, each accepted when `bs.clear()` runs before `GS[0]`
is read (each needs a reject case): `fn later() { let GS2 = tmp[..];
GS.append(GS2[..]); }`, `tmp` holding a view of `bs`; and `fn later() {
GS.append(GS2[..]); }` called from `twice() { later();
GS2.push(bs[0].name[..]); };` (`twice<{F}>` calling `F` twice).

No case pins the accept of the straight-line form: `later();
print(f"{GS[0]}");`, and `later(); GS2.clear(); print(f"{GS[0]}");`
without the clear in `later`, are valid and accepted. Need an ok case.
