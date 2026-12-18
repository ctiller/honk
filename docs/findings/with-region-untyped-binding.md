# An untyped binding of a `with` region's non-fixed value

```honk
capability Get { fn get() -> i64[>..]; }
fn outer() -> i64[>..] {
    var g: i64[>..] = [1];
    let r = with Get { fn get() { var h: i64[>..] = [4]; h } } { Get::get() };
    g
}
```

honkc accepts this (`r` is `[4]`). honki rejects it: "a non-fixed value
bound by reference must name storage", at the `with`. honki binds an untyped
`let` of a non-fixed value by reference unless the initializer is an rvalue
or one of the constructs that copy a branch's value, and a `with` is neither.

What the text says:

* `docs/design/language/04.1-values-and-passing.md` (§4.1) lists the
  constructs whose value is copied from the selected branch at an
  un-annotated `let`/`var`: "an `if`, `match`, `block`, `loop` or bare
  `{ }`". `with` is not among them.
* `docs/design/03-effects-and-lowering.md` (§3.1) gives a region's value when
  an effect member unwinds: "the `with` expression's value is `e`, which has
  the region's result type". Nothing says what the value is when the body
  completes, or whether it is an rvalue.

Question: when its body completes, is a `with` expression's value its body's
value, copied as §4.1's constructs copy a branch's (so the binding above is
valid), or something an untyped binding must name as storage?
