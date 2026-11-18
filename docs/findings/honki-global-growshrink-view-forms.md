# honki lets a global hold a grow-shrink view by conversion or in a struct

`honki/check/globals.honk`'s `gs_global` finds a global grow-shrink array
only as a slice, `bytes_of`, or a branch of them
(`tests/errors_tc/growshrink_global_view_typed.honk`). honki accepts
both globals below, where language §5.2 ("No global holds a reference or
slice into a grow-shrink array") and §3.10 (an array reaching a slice
destination is its `[..]`) reject them (honk0 rejects both):

```honk
let gs: i64[>..<] = [1, 2];
let gv: const i64[:] = gs;
struct H { v: const i64[:] }
let gh = H { v: gs[..] };
```

(each tried as its own program).

Fix: judge every view a global's initializer holds, converted or inside
a value, against grow-shrink storage; add both as cases.
