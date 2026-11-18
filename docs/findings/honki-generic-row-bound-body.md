# honki does not bound a generic instance's body by its written row

`docs/design/03-effects-and-lowering.md` §3.1: a written row bounds its
function. `honki` rejects `fn read() -> i64 / { Count<bool> } {
Count<i64>::get() }` but accepts and runs, with both `Count<i64>` and
`Count<bool>` installed,

```honk
fn read<T>() -> i64 / { Count<T> } { Count<i64>::get() }
... print(f"{read<bool>()}");
```

printing the `Count<i64>` handler's value; likewise when the body calls
`fn inner() -> i64 / { Count<i64> }`. `honki/check/rows.honk` reads an
instance's written row with its type arguments only where a caller is
judged against it.

Fix: judge each instance's body (or the declaration, for every `T`)
against its written row read with its type arguments.
