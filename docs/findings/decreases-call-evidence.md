# Call evidence on a function with only `decreases` covers nothing

`docs/design/04.8-evidence-scope.md` gives a call's evidence the callee's
`requires` and the arguments, and puts a `decreases` claim's evidence before
its own `;` on the declaration (language §7.8). So in

```honk
fn down(n: i64) -> i64 decreases n; { if n <= 0 { 0 } else { down(n - 1) } }
let k = down(a)⚠️;
```

the mark covers no obligation and should be an error. `call_raises` in
`honki/check/evcover.honk` (and its `honkc`/`honk0` counterparts) counts a
callee with a `decreases` as raising one, so `honki` accepts it.

Fix: count only `requires` (and refined or limited parameters), with a
rejection case.
