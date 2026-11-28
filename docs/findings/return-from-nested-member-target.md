# Which `with` decides a `return … from` reached through two members?

`docs/design/03.4-handler-scope.md` and `docs/design/language/07.9-return-from.md`
("Static extent check") send a `return … from f` in a member body, "or in
any function a member body calls", to the innermost `f` active outside
*that handler's* `with`. When a member calls a function that installs
another handler, whose member does the `return`, two `with`s qualify:

```
fn f(n: i64) -> i64 / { Fail } {
    fn g() -> i64 {
        return with Fail2 { effect fail2() { return 100 from f; } } { Fail2::fail2() };
    }
    if n == 0 { return Fail::fail() + 1000; }
    return with Fail { effect fail() { resume g() } } { f(n - 1) + 1 };
}
// main: with Fail { effect fail() { resume 7 } } { print(f"{f(1)}") }
```

The `return` is in Fail2's member, which is also in a function (`g`) that
Fail's member calls.

- Fail2's `with` (in g) has f(0) as its innermost f outside. The return
  ends f(0), and the program prints `101`. honki does this.
- Fail's `with` (in f(1)) has f(1) as its innermost f outside. The return
  ends f(1), and the program prints `100`.

Question: is it the innermost enclosing member's `with` that decides (101),
or the outermost one's (100)? honkc/le/EFFECTS.md implements 101, stamping
the target only where none is set yet, until this is answered.
