# honki judges a field default's excl member call where the default is written

`docs/design/language/03.2-structs.md` (Defaults): "Defaults execute in
field order at construction", so an `excl` member a default calls is an
excl use at the construction that omits the field
(`docs/design/03.7-capability-instances.md`), judged against what is live
there.

honki (`honki/check/literals.honk`) checks a generic struct's default at
its first construction and records its shrink at the default's own
position, where every later use of a holder counts; a non-generic
struct's default is checked where the struct is declared and shrinks
nothing at the construction. With `capability Data { fn zap() -> i64
excl; fn all() -> i64[>..<]&; }` and `struct S<T> { x: i64 = Data::zap()
}`:

* `let r .= Data::all()[0]; print(f"{r}"); let s = S<u8> {};`, valid
  (`r` is dead at the construction), is rejected at the default (3:24);
  with a non-generic `S` it is accepted.
* `tests/errors_tc/field_default_shrink.honk` (`r` read from `fn first()
  { data[0] }`, used after `S<u8> {}`) is accepted: `r` is not rooted in
  `data` either. That blocks the case.

A fix exists and was held back to land on its own: shrink at the
construction what the default shrinks, reported at the default's call,
and root a member's reference into part of its handler's state there.
