# honki crashes on an array literal of reference results

```honk
struct Node { next: Node&<u32>?, v: i64 }
fn pair(ns: Node[>..]&) -> Node& {
    let a .= ns.push(Node { v: 1 });
    return ns.push(Node { next: a, v: 2 });
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var ns: Node[>..] = [];
    let a: (Node&)[1] = [pair(ns)];
    print(f"{a[0].v}");
}
import os;
```

`honki check` and `honki run` exit 70: "index 3 out of bounds
(length 3)" at `honki/check/moves.honk:267`. Neighbour of
`tests/errors_tc/relref_copy_ref_call_array.honk`. honki must judge it
(accept, or reject per `docs/design/language/03.8-references.md`), not
crash.
