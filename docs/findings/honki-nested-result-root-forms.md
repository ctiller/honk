# honki roots a nested function's reference result only in a few shapes

`honki/check/nestcall.honk` `nested_result_root` roots the result of a
nested body not yet checked only when a returned expression is a place
path ending in a captured name.
`docs/design/language/09.2-roots-and-depth-check.md` (return, merged values)
and `docs/design/language/05.1-grow-only-arrays.md` rules 1 and 3 reject
each of these, as honk0 does. In `outer` with `var buf: i64[>..] = [1, 2];`
and `var o: i64[>..] = [7];`, each called from a sibling `fn mid()` (so
`first`'s body is unchecked at the call) that then does `buf.clear();
buf.push(5);` and prints `r`, `honki run` accepts:

* `fn first() -> i64& { let t .= buf[0]; return t; }`, `let r .= first();`
* `fn first() -> i64& { return pick(buf); }` (`pick` returning `xs[0]`);
* `return if c { buf[0] } else { buf[1] };`;
* `var r: i64& .= o[0]; r .= first();`;
* `use2(first(), clr())`, `clr` clearing `buf`.

honki also accepts `tests/errors_tc/shrink_global_let_stale_capture.honk`
(nested `pick` returns `out`, which its nested `keep` sets to `s` after
`s = bs[0].name[..]`) and `shrink_global_let_stale_slot.honk` (nested
`pick` returns `s`, assigned by `aim(s, bs[0].name[..])` through a
reference), each clearing `bs` while `P = pick()` is used.

Fix: root these results as a checked body's are; add each case.
