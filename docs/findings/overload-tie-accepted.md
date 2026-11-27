# Two identical function declarations in one namespace are accepted

`docs/design/language/07.1-declarations-and-generics.md` (static overload
resolution) ranks candidates by their worst argument match and says
"Ties are compile errors"; §11.1 allows two declarations of one name in a
namespace only as overloads.

honkc accepted `fn is_k(i: i64, k: i64) -> bool` declared both in
`honkc/be/opt/vvec.honk` and in a new file of the same namespace
(`beopt`), and resolved `vvec.honk`'s calls to the other declaration
without a diagnostic. The vectorizer's validator then read the wrong
function's results and crashed at run time (found 2026-11-27 while adding
`split_slot.honk`, whose helpers were renamed).

The two exact matches tie, so each call of `is_k` should be rejected.
Neither the acceptance suite nor honkc's own build covers two
same-signature functions in one namespace across files.
