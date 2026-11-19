# honki misses most excl uses a field default makes at a construction

`docs/design/language/03.2-structs.md` (Defaults): "Defaults execute in
field order at construction", so an `excl` member a default calls is an
excl use there (`docs/design/03.7-capability-instances.md`). honki
(`honki/check/literals.honk` `check_fields`) judges a default's shrinks
at a construction only where it checks the default: a generic struct's
first instantiation, which need not be a construction (an uncalled
`fn two(s: S<u8>) -> i64 { s.x }` declared before `main` takes it, and
`main`'s `S<u8> {}` then goes unjudged). With `capability Data { fn zap() -> i64 excl; fn
all() -> i64[>..<]&; }` (handler `Own(var data)`, `all` returning
`data`), `let r .= Data::all()[0];` and `print(f"{r}")` after the
construction, honki accepts each of these invalid programs:

* `struct S { x: i64 = Data::zap() }`, `let s = S {};` (non-generic);
* `struct S<T>` likewise, `S<u8> {}` built once before `r` and again
  after it, or first in another function;
* `struct S { x: i64 = helper() }`, `fn helper() -> i64 / { Data }
  { return Data::zap(); }`;
* `two(Data::all()[0], S<u8> {})` (an earlier operand, §5.1).

Each needs a reject case. Candidate fix: shrink, at every construction
taking the default, what checking the default shrank.

No case pins two verdicts honki now makes: the generic `let r .=
Data::all()[0]; print(f"{r}"); let s = S<u8> {};` is accepted (valid:
`r` is dead there; needs an ok case), and with `fn first() -> i64&`
returning `data[0]`, `let r .= Data::first(); Data::zap();
print(f"{r}")` is rejected at the zap call (§3.7; needs a reject case).
