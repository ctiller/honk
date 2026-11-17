# References lose their aliased target's const qualification

Aliases are transparent in `docs/design/language/03.2-structs.md`, and
`docs/design/language/09.5-writability.md` forbids modifying const value
fields. `honki/check/decls.honk` resolves a reference's target through
`resolve`, discarding the value qualification returned by `resolve_arg`:

```honk
import os;
struct C { n: i32 }
type A = const C;
fn f(x: A&) { x.n++; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var c = C { n: 41 };
    f(c);
    print(f"{c.n}");
}
```

Interpreters built from `3b0235e7` and `5af794c0` both print `42` and
exit 0. `honk0 check` rejects the increment. Preserve target qualification
when forming a reference and enforce it on writes through that reference.
