# `super::C` written in another capability's member inside a member for C

```honk
let r = with C { fn m() -> i64 { 10 } } {
    with C {
        fn m() -> i64 {
            let v = with D { fn d() -> i64 { super::C::m() } } { D::d() };
            v + 1
        }
    } {
        C::m()
    }
};
```

`super::C::m()` is written in D's member `d`, which sits inside the inner
C handler's member `m`.

What the text says, in `docs/design/03.4-handler-scope.md` (effects
§3.4): inside a handler's member body for `C`, "`super::C::m(...)`,
`super::C.p`, and calls to any other capability `D != C` ... are handled
outside the `with` that installed the handler", and "Writing `super::`
outside a handler body for `C`, for anything other than `C`'s member or
pool, or where no enclosing handler for `C` exists, is a compile error".
The call is inside a handler body for `C` (the inner `m`) and also inside a
handler body for `D` (`d`); the text does not say which of the two a
`super::` written there belongs to.

honki accepts it and the call reaches the outer C handler, so `r` is 11
(honki/tests/effects/super_in_inner_member_ok.honk). An earlier honki
change rejected it, taking the innermost handler body (D's) as the one
that counts.

Question: is `super::C::m()` written in a member for `D` that is itself
inside a member body for `C` allowed, naming the handler for `C` outside
the `with` that installed that C member's handler, or is it outside a
handler body for `C` because the innermost member body around it is D's?
