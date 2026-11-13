# honki's checkfree voids facts for changes after the index

`changes()` in `honki/check/checkfree.honk` looks at the whole
then-branch, and a voided fact is an error, so honki rejects
`if 0 <= j && j < a.len { let x = a[j]; j = 5; return x; }`, the loop step
`if 0 <= j && j < a.len { t += a[j]; j++; } else { j++; }`, and `let r =
&j; let q = peek(r);` with `peek(x: const i64&)`, all with "nothing shows
j < a.len"; honk0 and honkc accept them (§10.5: "while a and i are
unchanged"). Fix: only a change between the guard and the index voids the
fact, and only a binding that can write counts.
