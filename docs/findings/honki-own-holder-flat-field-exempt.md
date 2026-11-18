# honki accepts a local whose field views its own shrunk field, named after only through a flat field

`honki/check/shrinks.honk` (`judge_shrinks`) exempts the holder whose
storage is shrunk when it is named after the shrink only through a field
holding no view. Language §5.1
(`docs/design/language/05.1-grow-only-arrays.md`) makes a variable live
wherever it is named, and rule 4 forbids a live value holding a reference
into the array; §9.6's field-granular "a reference it holds ... and the
function uses later" is said of an excl parameter's target inside the
function, and to an excl lend of the whole holder
(`tests/errors_tc/held_ref_tail_elem_ref.honk`: "main reads only b.r after
the call, so the call itself is fine"). `honki check` accepts this, a
shrink of the holder's own field, which main's honki rejected:

```honk
struct Walk { n: i64, start: const u8[:], path: u8[>..] }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var w = Walk { n: 4, start: "", path: [] };
    w.path.push('a');
    w.start = w.path[..];
    w.path.clear();
    print(f"{w.n}");
}
import os;
```

and `clr(excl w.path);` (`fn clr(p: excl u8[>..]&) { p.clear(); }`) in
place of the clear. Options: reject it (§5.1 as written), or state in
§5.1 that a holder's use of its own flat fields does not keep the views it
holds into its own storage live; add the case either way.
