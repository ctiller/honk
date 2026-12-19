# A function value whose returns name a variable on one path and give a call's reference on another

```honk
fn arr(a: i64[>..]&) -> i64[>..]& {
    return a;
}
fn put<{F}>() {
    var y = F();
    y.push(4);
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var g: i64[>..] = [1, 2];
    let c = args.len > 5;
    fn h() {
        if c {
            return arr(g);
        }
        return g;
    }
    put<h>();
    print(f"{g}");
}
import os;
```

`docs/design/language/04.1-values-and-passing.md` (§4.1): "Calling a function
value is a call, not one of these constructs: its value is a temporary even
where its body's value names a variable (§9.2)."
`docs/design/language/07.1-declarations-and-generics.md` (§7.1): "If that
return yields a reference to a non-fixed value, a non-fixed lvalue, or an
explicit `&x`, the return type is a reference."

On one path `h`'s value names `g`; on the other it is a call's reference to
`g`. honki copies wherever any return or the tail names a non-fixed
variable, so the program prints `[1, 2]`; honkc prints `[1, 2, 4]`.

Question: is the call of `h` a temporary copy, as one whose body's value
names a variable is, or the reference its other path gives?
