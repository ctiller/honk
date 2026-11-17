# Writability of a view loaded from a temporary holder

`docs/design/language/09.2-roots-and-depth-check.md` says views into
temporaries are read-only and distinguishes what a temporary holds from
its own storage. `docs/design/language/09.5-writability.md` makes references
loaded through read-only paths read-only, but says copying a const value
yields a fresh writable value. It is unclear whether a reference loaded
from a temporary holder is reached through a read-only path:

```honk
struct Cell { n: i32 }
struct Box { r: Cell& }
fn id(b: Box) -> Box { b }
fn write(b: Box) { id(b).r.n = 7; }
program main(args: const u8[:][:]) / {} {
    var n = Cell { n: 0 };
    write(Box { r: n });
}
```

The self-built compiler at `b35e808f` and reference checker at `660f230e`
accept this. Preserving path writability in compiler slot loads rejects
it at 4:20. `tests/lifetimes/holder_param_exact.honk` and
`tests/lifetimes/holder_param_summaries.honk` require analogous mutations
through `id(w).a` and `id(v).r` to succeed.

Decide whether loading a view from a temporary holder preserves its stored
right or inherits temporary-path read-only access. Align those cases and
the reference checker with that decision; do not infer a language rule
from the compiler's current provenance representation.
