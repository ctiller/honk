# honki accepts a resizable struct as a non-final field

Language §3.4 (`docs/design/language/03.4-placement-rules.md`) permits a
resizable value only as the final field of an ordinary struct,
"recursively making the containing struct resizable". `honki run`
accepts this and prints `5`; honk0 and honkc reject it (`resizable field
w of struct O must be the final field`). `tests/errors_tc/resizable_mid.honk`
covers only a directly resizable field:

```honk
struct Walk { n: i64, path: u8[>..] }
struct O { w: Walk, after: i64 }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var o = O { w: Walk { n: 1, path: [] }, after: 5 };
    o.w.path.push(97);
    print(f"{o.after}");
}
import os;
```

Fix: treat a field of a resizable struct type as resizable in honki's
placement check; add this under `tests/errors_tc/`.
