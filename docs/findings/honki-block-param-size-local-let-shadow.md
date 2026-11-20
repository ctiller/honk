# honki resolves shadowed global instead of local `let` constant in block parameter array size

`docs/design/language/03.3-the-array-family.md` §3.3 and
`docs/design/language/11.1-modules-and-globals.md` §11.1 resolve a
constant name in a block parameter's array size expression lexically.

With global `let K = 9;` and local `let K = 3;`,
`apply([1, 2, 3]) { v: i64[K + 0] => v.len }` is rejected by `honki`
(`expected a value of type i64[9], got i64[3]`) because
`honki/check/funval.honk` resolves `K` to the global instead of the
shadowing local `let` constant (`honk0` accepts it).

Fix: resolve local `let` constants from the block's captured scope snapshot
before falling back to globals when evaluating block parameter array sizes,
and add an acceptance case.
