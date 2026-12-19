# Whether `return ... from f` in another function infers f's result type

```honk
import os;
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    fn f() {
        fn inner() { return 7 from f; }
        inner();
        return 8;
    }
    print(f"{f() + 1}");
}
```

```honk
import os;
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let c = args.len < 5;
    fn f() {
        fn inner() { if c { return "str" from f; } }
        inner();
        return 8;
    }
    print(f"{f()}");
}
```

What the text says: `docs/design/language/07.1-declarations-and-generics.md`
(§7.1): "Return types may be omitted when inferable from the first evaluated
`return` statement". `docs/design/language/07.9-return-from.md` (§7.9):
"`return E from f` is `__Return_f<R>::ret(E)`, `R` being `f`'s result type",
and "`E` is checked against `R` as a returned value is". Neither says
whether a `return ... from f` written in a function `f` calls is one of the
`return` statements `f`'s result is inferred from, nor how "first evaluated"
orders it against `f`'s own `return` across that call.

honki infers from `f`'s own returns only. The first program is rejected,
`f` being `()` ("operator + cannot be applied to () and i64"), since
`return 8;` follows a call that never returns; the second is rejected at
`"str"`. honkc takes the `return ... from` as first: it prints `8`, and
rejects the second at `return 8;`. With `return &g from f` as the only
reachable return, honki stops at a use of `f()` with "does not define this
yet".

Question: is a `return ... from f` in a function `f` calls one of the
returns `f`'s omitted result type is inferred from, and if so, which is
"first evaluated" in the second program?
