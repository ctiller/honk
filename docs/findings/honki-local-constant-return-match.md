# honki disqualifies a local constant returned or matched on

`docs/design/language/03.1-scalars.md` §3.1 makes a local `let` whose
contents are not mutated a named constant that may size an array.
`honki/check/nonneg.honk`'s `let_only_read` counts neither a `return`ed
value nor a `match` scrutinee as a read, so `honki` rejects (as main's
does), with "array size n names a local variable, not a constant":

* `fn f() -> i64 { let n = 3; let a: i64[n] = [1, 2, 3]; return n; }`
* `let n = 3; let s = match n { 3 => "three", _ => "other" };
  let a: i64[n] = [1, 2, 3];`

Neither use can mutate `n`. `return n + a.len` is accepted.

Fix: count a by-value `return` value and a `match` scrutinee of a
fixed-size integer as reads (or apply the fix of
`docs/findings/honki-local-constant-overconservative.md` to every use).
