# Is a variable copied implicitly into an un-annotated fill or array literal?

`docs/design/language/04.1-values-and-passing.md` forbids a non-fixed
lvalue at a value-typed destination and binds it by reference at an
un-annotated `let`; it does not say what an element of an un-annotated
array literal or fill is. With `var base: u8[] = "ab";`:

* `honki` (`honki/check/literals.honk`) accepts both `let c = [base; 3];`
  and `let c = [base, base];`, binding each element as a view (`c[0]`
  prints `ab`);
* `honk0` makes `[base; 3]` an array of copied `u8[]` elements (so
  `c[0]` is rejected, §3.3) and rejects `[base, base]` ("base is not
  fixed-size and is not copied implicitly").

Options: both are value-typed destinations (reject both, or copy both);
or both bind by reference as the un-annotated `let` would (accept both,
as slices). Then add cases under `tests/typing/`.
