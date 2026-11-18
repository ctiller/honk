# honki crashes running a slice bound to an empty array literal

`honki run` on this program, which `honki`'s checker accepts:

```honk
import os;
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let s: i64[:] = [];
    print(f"{s.len}");
}
```

ends with honki's own `honk runtime error: index -1 out of bounds`, from
`store` in `honki/run/state.honk` (a store to storage -1), not an outcome
of targets §5.1. Seen identically on main (`6dec9496`) and with the memory
capability change. `honkc` rejects it: "storing a read-only slice of type
const i64[:] in a slot of type i64[:] (§9.5)".

Fix, one of: the reference checker rejects it as `honkc` does, if
`docs/design/language/09.5-writability.md` makes `[]` a read-only slice
here; or `honki` gives the empty literal a storage (or a slice naming
none) that `store` accepts. Either way, add an acceptance case under
`tests/` with the intended oracle.
