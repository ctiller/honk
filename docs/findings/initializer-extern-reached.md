# An extern fn an initializer can reach but does not call

```honk
import os;
extern fn c_getpid() -> i32 / {} = "getpid";
fn pid(ask: bool) -> i32 {
    if ask {
        return c_getpid();
    }
    7
}
let g: i32 = pid(false);
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{g}");
}
```

honki runs this and prints 7: it evaluates the initializer, which never
calls `c_getpid`. honkc also accepts it and prints 7. It rejects an extern
call only where the initializer surely makes one, so reaching `c_getpid`
through `pid`, on a path not taken, is allowed. (`c_getpid` is declared
`/ {}`: an `extern fn` without a row performs `Foreign` (§7.10), which an
initializer's empty row rejects whether or not the call runs.)

What the text says:

* `docs/design/language/11.1-modules-and-globals.md` (§11.1, lines 114-115):
  "An initializer may use constant expressions and call Honk functions calling
  no `extern fn`".
* The same list, lines 117-118: "Unhandled `Abort` (`Check`, effects §3.3,
  `Check::stack` past budget, or `abort(...)`) and `exit` are errors."
* Line 112: "Global initializers run at compile time".

The text doesn't say whether `pid` above, which has an `extern fn` call on a
path this initializer doesn't take, is a function "calling" one.

Question: does "Honk functions calling no `extern fn`" mean functions from
which no `extern fn` call can be reached, so the program above is rejected
statically, or only that evaluating the initializer must not call one, so
the program above is valid and an initializer fails only when an extern call
actually runs?
