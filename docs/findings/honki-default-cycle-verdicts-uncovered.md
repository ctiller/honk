# honki verdicts on calls in parameter defaults no case pins

Each needs an acceptance case under `tests/`.
`docs/design/language/07.1-declarations-and-generics.md`: "§7.8 treats a
default as the omitted call argument", so `honki/check/cycles.honk` adds
the calls in a call's omitted defaults to the calling function's edges and
judges them by `docs/design/language/07.8-recursion.md` there.

Rejected (main accepted), with `build(n: i64) -> u8[]` returning `"x"`
for `n <= 0`:
1. `fn label(s: i64 = build(0).len)` and `let buf: u8[] = "abc"; let k =
   label();` in `build` (also with `label<T>(x: T, ...)` called as
   `label(1)`): "build calls into its recursive cycle while non-fixed-size
   local buf (declared at line 3) is in scope", at the default's call.
2. `fn label(s: u8[] = build(0))` called as `label()` in a `for` loop
   statement of `build`, or as `return f"{label()}";`: "build calls into
   its recursive cycle through build, whose non-fixed-size result would
   land in a temporary here", at the default's call.
