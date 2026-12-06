# A local alias does not hide an enclosing generic parameter

`docs/design/language/11.1-modules-and-globals.md` §11.1 resolves names
from the innermost scope, so the block's alias `T` hides the function's
generic parameter in this valid program:

```honk
fn outer<T>(x: T) {
    type T = i64;
    fn f() -> T { 2 }
    f();
}
program main() / {} { outer(false); }
```

`honki check` and `honki run` instead reject the return with “expected a
value of type bool, got i64”. Renaming only the outer parameter and its
annotation to `U` makes both commands exit 0.

`honki/check/typeargs.honk`'s `named_arg` returns the matching generic
environment entry before looking for a closer block declaration. Resolve
the lexical declaration first, then substitute a generic argument only
when that declaration is the generic parameter.
