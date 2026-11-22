# honki drops a holder's initial root on field `.=` rebinding

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`), §5.1
(`docs/design/language/05.1-grow-only-arrays.md`), and §9.5
(`docs/design/language/09.5-writability.md`) specify flow-insensitive root
union: every store into a holder `h` (initialization, field `.=`, or whole
assignment carrying references) joins into `h`'s roots; only a reference-free
overwrite empties it. Both forms below must therefore be rejected at
`spare.clear()`:

```honk
struct Node { v: i64 }
struct H { r: Node& }
// in main:
var spare: Node[>..] = [Node { v: 1 }];
var pool: Node[>..] = [Node { v: 2 }];
var h = H { r: spare[0] };
h.r .= pool[0]; // or: h = H { r: pool[0] };
spare.clear();
print(f"{h.r.v}");
```

`honkc` rejects both forms, and `honki` rejects `h = H { r: pool[0] };`, but
`honki` still accepts `h.r .= pool[0];`. Fix `honki` to reject both and add
acceptance cases for both forms under `tests/errors_tc/`.
