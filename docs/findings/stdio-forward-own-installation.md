# Whether tests/effects/stdio_forward.honk should forward with `super::`

```honk
with Stdio {
    fn write_out(text: const u8[:]) { Stdio::write_out("> "); Stdio::write_out(text); }
    ...
} {
    print("alpha");
}
```

`tests/effects/stdio_forward.honk` expects `> alpha`: each
`Stdio::write_out` in the member goes to the handler outside the `with`, here
the default one around `main`. Its comment quotes the earlier text: "An
operation in a handler's body is handled outside the with that installed it
(effects §3.4)".

What the text says now, `docs/design/03.4-handler-scope.md` (effects §3.4):
"Inside a handler's member body for capability `C`, `C::m(...)` and `C.p` name
that handler's own installation and pools, while `super::C::m(...)`,
`super::C.p`, and calls to any other capability `D != C` (whether in the
member body or in a function it calls) are handled outside the `with` that
installed the handler".

Read that way, the member's `Stdio::write_out` calls itself again and the
program never ends; with `super::Stdio::write_out` it prints what the test
expects. honki and honkc both give the test the earlier meaning today, and
neither has `super::`.

Question: should the test forward with `super::Stdio::write_out` (and the
same for its other members)?
