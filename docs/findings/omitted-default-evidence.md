# Does a call's evidence cover an omitted default's obligations?

`docs/design/language/07.1-declarations-and-generics.md` evaluates an
omitted default at the call site, and §7.8 treats it as the omitted
argument. `docs/design/04.8-evidence-scope.md` gives a call's evidence
its arguments. Neither says whether an omitted default is one of them.

```honk
let Z: i64 = 0;
fn need(x: i64) -> i64 requires x > 0; { x }
fn g(x: i64, y: i64 = need(Z)) -> i64 { y }
let k = g(a)⚠️;   // a = 1
```

- `honki` rejects the mark as covering nothing (main's `honki` ran it
  and failed `need`'s `requires`);
- `honkc` and `honk0` print 0, checking no `requires` for the default.

Options:

1. The call's evidence covers each omitted default's obligations: the
   mark covers `need`'s `requires`, the run fails it (exit 70).
2. A default's obligations need evidence in the default itself
   (`y: i64 = need(Z)⚠️`): the mark covers nothing and is an error, and
   the default without evidence is rejected.

The same question arises for a struct field's default, which
`docs/design/language/03.2-structs.md` evaluates at construction:
`take(S { })⚠️` with `struct S { f: i64 = need(Z) }`. `honki` rejects
the mark (main's ran it and failed `need`'s `requires`), and `honkc` and
`honk0` print 0. A field whose type is refined, `b: (i64 where it > 0) = 1`,
raises the same question for `S { a: n }⚠️`: `honki` counts the default's
conversion as the literal's and accepts the mark, where main rejected it.
