# Is a `defer` in a block literal written in a global initializer allowed?

`docs/design/language/06.6-defer.md` rule 4 says a `defer` "must reside
inside a function body or block; it cannot appear in global initializers".
A block literal's body written in an initializer is both:

```honk
fn note() {}
fn apply<{F}>() -> i64 { F() }
let g: i64 = apply() { defer note(); 1 };
```

honki, honk0 and honkc accept it and print 1. The comment of
`tests/errors_tc/defer_global_function_value.honk`, "Nor does a function
value written in it", reads either way.

Options: (a) a block literal's body is a block, whose exit runs its
`defer`; (b) no `defer` anywhere in an initializer's text. Then a case for
the choice, and the comment reworded to match.
