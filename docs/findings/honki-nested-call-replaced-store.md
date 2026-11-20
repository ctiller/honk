# honki rejects a nested call whose store into its parameter was replaced before its shrink

`honki check` rejects, at `set(s)`, "cannot call set: it shrinks g while
p is still used, and p may refer into g (§5.1)":

```honk
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var g: u8[>..] = [];
    g.append("xyz");
    var h: u8[>..] = [];
    h.append("uv");
    var a: u8[>..] = [];
    a.append("ab");
    var s = a[0..1];
    fn set(p: u8[:]&) { p = g[..]; p = h[..]; g.clear(); }
    set(s);
    print(f"{s}");
}
import os;
```

`set` assigns `s` (through `p`, language §3.8,
`docs/design/language/03.8-references.md`) a view of `g`, then one of
`h`, before it clears `g`: when the clear runs and after the call, `s`
views `h` only, so nothing live refers into `g` (§5.1, §9.6). The call's
judgment (`apply_nested`, `honki/check/storesum.honk`, with
`arg_views_shrunk` in `honki/check/nestsum.honk`) adds each store the body
makes into the argument and drops none. The program needs an ok case;
the fix is to follow the body's stores in order (the last whole
assignment replaces the earlier ones).
