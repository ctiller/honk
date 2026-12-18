# Whether an overload taking a writable reference is a candidate for a temporary

```honk
fn f<T>(x: T&) -> i64 { return 1; }
fn f(x: f64) -> i64 { return 2; }
var n: i64 = 3;
let c = true;
print(f(7));
print(f(n + 1));
print(f(if c { 1 } else { 2 }));
```

honki picks `f<T>(x: T&)` for all three and rejects each with "a mutable
reference argument must name storage", and does the same where the first
function is `fn f(x: i64&)`. honkc prints `2` for all three. (A honki change
under review left the generic one out for `f(7)` alone, judging by the
argument's form; it was taken back for want of text.)

What the text says near this, in
`docs/design/language/07.2-parameter-passing.md` (§7.2): "Mutable reference
parameters reject temporaries (§9.2)". `docs/design/language/07.1-declarations-and-generics.md`
(§7.1) ranks candidates by how each argument matches its parameter, and does
not say whether a parameter that rejects the argument makes its function no
candidate or a candidate whose call is then an error.

Question: where another overload could take a temporary argument, is a
function whose parameter at that position is a writable reference
(`T&`, generic or not) a candidate at all, so that the call picks it and is
rejected, or is it left out, so that the other overload is called?
