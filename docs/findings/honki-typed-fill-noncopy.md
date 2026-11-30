# honki accepts a non-fixed variable as a typed fill's value

Language §4.1 (`docs/design/language/04.1-values-and-passing.md`): a fill
`[v; n]`'s value goes into each slot, a value-typed destination, so a
variable of a non-fixed type there is not copied implicitly.

With `var base: u8[] = "ab";`, `let copies: u8[][>..] = [base; 3];` (a
typed destination) is accepted by honki (`honki/check/literals.honk`,
`check_array_lit`'s typed fill path) and rejected at the value by honkc and
honk0 ("base is not fixed-size and is not copied implicitly"). The
unannotated form is `fill-unannotated-variable.md`.

The same path covers a tracked (linear) value: with `tracked struct Parcel
{ bytes: u8[], ... }`, `let ps: Parcel[>..] = [a; 1];` is accepted by honki
and honkc. §4.1 makes a fill's element "an error unless it transfers a
linear value under §9.8", and §9.8 moves a tracked value into a by-value
destination and forbids `copy` of it.

Separately, honki rejects the linear element form `let ps: Parcel[>..] =
[a];` and the unannotated `[a; 1]` as "not copied implicitly ... pass
copy(a)", which honkc accepts; that advice is one §9.8 forbids.

Questions:

1. Does §4.1's rule for a fill's value apply at a typed destination as it
   does in an unannotated literal?
2. For a tracked value, is `[a; n]` (n <= 1) and `[a]` a move under §9.8 at
   every destination, so that honki's rejection of `[a]` is wrong?
