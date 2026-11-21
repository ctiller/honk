# honki roots a captured local nowhere in another nested function or a block

`honki/check/roots.honk`'s `root` takes a captured variable (`R_UPVAL`) as
static data, and `honki/check/retroots.honk`'s `call_roots` reads a nested
function's summary term for a captured variable (and any untraced term) as
every written argument's where the caller does not declare that variable:
none, for a nested function without arguments. So honki accepts each of
these, which language §9.2 (Store, Return) and §7.5 reject (honkc does,
at 4:47 below and at the `return`, store or `walk`'s return in the rest):

```honk
fn walk(kept: (const u8[:])[>..]&) {
    var mine: u8[>..] = "abc";
    fn get() -> const u8[:] { return mine[..]; }
    fn put(k2: (const u8[:])[>..]&) { k2.push(get()); }   // or k2.push(mine[..])
    put(kept);
}
```

`each(1) { i => return get(); };` in a `walk` returning `const u8[:]`
(`each<{F}>` calling `F(i)`); `each(1) { i => kept.push(mine[..]); };`;
and a nested `get` whose untraced return leaves `mine` (`for x in arr {
return x; }`, `arr` holding `mine[..]`, or `return { let y = mine[..]; y
};`) returned by `walk`. A nested function returning `mine[..]` called
where `mine` is declared is rooted at `mine` (fixed, with
`tests/errors_tc/nested_result_captured_return.honk`). With `var buf:
i64[>..] = [1, 2];` in `main`, each `fn first() -> i64&` here, called in
a sibling `fn mid()` that clears `buf` while the result is used, is
accepted, and rejected called in `main`: `let t .= buf[0]; return t;`,
`return pick(buf);` (`pick` returning `xs[0]`), `return if c { buf[0] } else { buf[1] };`, and
`return buf[0];` rebound by `r .= first()` or given as
`use2(first(), clr())` (`clr` clearing `buf`).

Fix: root a captured variable where its declaring function holds it, at
the depth of the call that reaches the nested function or block, and read
a nested callee's untraced terms as every variable it captures too.
