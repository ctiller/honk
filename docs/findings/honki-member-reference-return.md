# Explicit member returns reject references to handler storage

`docs/design/03-effects-and-lowering.md` §3.1 gives a `fn` member a
function body; `docs/design/03.7-capability-instances.md` permits references
to its installation's storage. This program prints `7` then `end` with
honkc at `4c4ea0a1`, but honki rejects it:

```honk
import os;
capability Cell { fn get() -> i32&; }
handler H(var n: i32) for Cell { fn get() { return n; } }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    with H(7) { print(f"{Cell::get()}"); }
    print("end");
}
```

On main, the error is an unrelated result-type mismatch. Repairing the
member's result context exposes a second rejection: `honki/check/call.honk`'s
`want_ref` treats `n` as storage that dies with the function. The same
problem affects an inline member returning a reference to an enclosing
local. Tail results use `honki/check/instances.honk`'s separate `member_ref`.

Judge explicit and tail reference results against the lifetime of the
member activation and handler installation, preserving writability and
rejecting references to member-local temporaries. Cover both named and
inline handlers, including invalid escapes.
