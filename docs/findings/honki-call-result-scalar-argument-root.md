# A returned call result is rooted in a scalar argument

`docs/design/language/09.2-roots-and-depth-check.md` lets a function return
a reference whose root is a global, and says parameters inherit roots from
each call site. Here `at`'s result is an element of the global `G`, so
`get` returns a reference rooted in `G`:

```honk
import os;
let G: i64[>..] = [10, 20];
fn at(uc: i32) -> const i64& { return G[(uc & 1) as i64]; }
fn get(uc: i32) -> const i64& { return at(uc); }
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{get(1)}"); }
```

The reference interpreter built from `1728c36a` rejects 4:33 with
`returning a reference rooted in uc, which dies with this function`
(`honki/check/roots.honk`); both compilers print `20`. `uc` is a by-value
`i32` that no reference can point into, and returning `G[...]` directly
is accepted. The same section lists temporary roots among its
unspecified shapes, so the contract does not settle which is right.

Options: specify that a call's reference result takes the roots of its
callee's specialized return, so this program is valid; or specify that
it is conservatively rooted in every argument, so both compilers must
reject it.
