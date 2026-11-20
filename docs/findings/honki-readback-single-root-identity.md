# honki loses a read-back's single recorded root where identity needs it

Language §9.5 read-back rules 2, 3 and 6
(`docs/design/language/09.5-writability.md`) let a reference read out of
a holder whose recorded stores all target one root keep that root, and
`index_of` (§3.3) and relative links (§3.9) need it. `honki` roots such a
read at the holder itself, or, through a narrowed optional, at the
optional's own slot (`honki/check/roots.honk` `owner`, `Ident`), so it
rejects:

```honk
struct Cell { v: i64 }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var cells: Cell[>..] = [Cell { v: 1 }, Cell { v: 2 }];
    var slots: (Cell&)[>..] = [];
    slots.push(cells[1]);
    print(f"{cells.index_of(slots[0])}");
}
import os;
```

(6:14, "this one is rooted at slots"). The same gap fails
`tests/lifetimes/growshrink_slot_stores.honk` (105:14),
`tests/lifetimes/holder_contents_readbacks.honk` (80:44) and
`tests/lifetimes/relative_readback_param.honk` (15:21, the link store
`pool[1].next .= n` for `let n = pool[0].plain`, `pool` a parameter:
`slot_owner` in `honki/check/roots.honk` keeps a narrowed optional's own
slot where identity is judged). Rooting it at what it names there
accepts `tests/errors_tc/relative_readback_*.honk` and
`index_of_*_other_root.honk`: `root` folds a holder's several store
roots into the deepest (`deeper`), and a parameter's read-back is exact
only per call, so the multiplicity is gone.

The same rooting rejects valid returns, in a function `-> i64&` taking
`p: i64&`, of what a local holds only `p`'s root for (rule 2, §9.2
Return), each needing an ok case: `var arr: (i64&)[1] = [p]; return
arr[0];` ("rooted in arr"), `s.push(p); return s[0];` ("rooted in s"),
and `st.push(p); return if c { st.pop() } else { p };` ("rooted in st").

Fix: carry a read-back's root set (or an inexact mark) from the holder's
store records into bindings and rebindings, and judge identity uses on
it.
