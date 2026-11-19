# honki names the wrong function for a shrink reached through a nested call

`honki/check/nestsum.honk` and `honki/check/nestcall.honk` record the shrink
a nested function's call makes through the functions it calls in turn, but
name the innermost one. In `outer` with `buf`, `fn step() -> i64 {
buf.clear(); return 0; } fn mid() -> i64 { return step(); }` and `other`
holding `let r .= buf[0];` across `let z = mid();`, honki reports "cannot
call step: it shrinks buf while r is still used" at the call of `mid`;
honk0 and honkc say "cannot call mid". §5.1's captured locals
(`docs/design/language/05.1-grow-only-arrays.md`) make the call of `mid`
the excl use.

Fix: name the function the call site calls; add the case.
