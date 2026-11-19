# A nested function's shrink of its excl parameter: verdict no case pins

`honki/check/storesum.honk` (`apply_nested`) judges a nested function's
shrink of an array lent to its `excl` reference parameter at the call's
excl use, not as a captured holder's shrink. With
`fn g(x: excl u8[>..]&) { x.clear(); }` nested in `main` and called
`g(excl a)` while nothing live refers into `a`, honki accepts, as
language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`, shrinks
across calls: rules 1 to 4 apply at the call) settles; 52ca4a557
rejected it, naming `x` as still used. No case pins the acceptance:
add an ok case under `tests/lifetimes/`.
