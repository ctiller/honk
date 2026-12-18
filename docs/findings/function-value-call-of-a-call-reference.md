# A function value's call whose body returns a call's reference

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
    fn f() {
        return arr(g);
    }
    put<f>();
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

`f`'s result is a reference: its return yields a reference to a non-fixed
value. Its body's value names no variable, but the call's (`arr(g)`).

honki and honkc both keep the reference: `y` names `g`, and the program
prints `[1, 2, 4]`. Where a return names `g` itself (`return g;` or
`return &g;`), honki copies, and `g` stays `[1, 2]`.

Question: is a function value's call whose body's value is a call's
reference to non-fixed storage a temporary copy of the pointee, as one
whose body's value names a variable is, or the reference?
