# How a value given for a `const T&` parameter ranks

```honk
fn f(a: i64) -> i64 { return 1; }
fn f(a: const i64&) -> i64 { return 2; }
let n: i64 = 7;
print(f(n));
print(f(7));
```

honki and honkc reject `f(n)` as ambiguous. For `f(7)`, honki prints `1` and
honkc reports the same tie. Beside `fn f(a: bool)` in place of the first,
honkc takes `f(7)` for `const i64&` and honki says no overload matches, though
honki accepts `f(7)` where the `const i64&` function is the only one.

What the text says near this, in
`docs/design/language/07.1-declarations-and-generics.md` (§7.1): "An argument
matches exactly a parameter of its type, or of its type with rights dropped",
with `T&` to `const T&` among the examples and no case of a value `T` to
`const T&`. "A literal matches its default type exactly and any other type of
its kind that it adapts to by coercion (rule 3)". The coercions rule 3 lists
are array-to-slice, literal fitting and implicit widening.

`docs/design/language/04.1-values-and-passing.md` (§4.1) says what a reference
parameter binds, not how the match ranks.

Question: does a value of type `T`, a variable or a literal at its default
type, match a `const T&` parameter exactly, by coercion, or not at all where
another overload takes `T`?
