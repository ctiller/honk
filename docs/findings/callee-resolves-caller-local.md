# A handled callee's function name resolves to its caller's local

`tests/effects/handled_callee_global_name.honk` (a known failure of both
compilers) covers a handled callee's global value name meeting a caller's
parameter. The function-name form, which rejects a valid program instead
of misrunning it, has no case. With `honk0` and `honkc` (source at
`10094219`), given

```honk
// m.honk
namespace m;
capability Cap { fn get() -> i64; }
handler Own(var s: i64) for Cap { fn get() { s } }
fn text(x: i64) -> i64 { x + 1 }
fn show(x: i64) -> i64 / { Cap } { text(x) + Cap::get() }
```

a caller `let text = 5; let r = with m::Own(1) { m::show(text) };` is
rejected at `m.honk:5:36`, `text is a variable, not a function`, against
`docs/design/language/11.1-modules-and-globals.md`'s names resolving
where written; with the local named `t` it prints 7. Add an accept case
of this program, `stdout` `7`.
