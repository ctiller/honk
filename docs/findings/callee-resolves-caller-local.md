# A handled callee's function name resolves to its caller's local

`tests/effects/handled_callee_global_name.honk` covers a handled callee's
global value name meeting a caller's parameter. The function-name form,
which rejects a valid program, has no case. With `honk0` and `honkc` (source at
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

The same cause (the handler's copy of `show` is declared at the `with`
and saw the locals and nested functions there) also miscompiled: in

```honk
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    fn text(x: i64) -> i64 { x + 100 }
    let r = with m::Own(1) { m::show(3) };
    print(f"{r} {text(0)}");
}
```

`show`'s `text(x)` called the caller's nested `text` (104, not 5). Both
compilers now resolve a handler's copy of a top-level function's names as
its source does, seeing at the `with` only the operations and copies made
for it (honk0 `lower_effects/rows.rs` `lexical_outer`,
`typecheck/handler_captures.rs`; honkc `le/le_rows.honk`,
`le/le_sitewalk.honk`, `tc/tc_handler_captures.honk`): the first program
prints `7`, this one `5 100`. Neither is covered: add accept cases for
both, with `m` an imported module (`stdout` `7` and `5 100`).
