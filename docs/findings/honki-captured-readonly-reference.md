# Captured read-only references become writable in honki

`docs/design/language/09.5-writability.md` forbids writes through `const T&`,
including captures under `docs/design/language/07.5-nested-functions.md`.
Both main `0056ec90` and `1d4aa284` accept and run this program with exit 0;
`honkc check` rejects the assignment at 1:53:

```honk
fn bad(n: const i32&) -> i32 { fn nested() -> i32 { n += 1; n } nested() }
program main(args: const u8[:][:]) / {} { let n: i32 = 42; bad(n); }
```

At `1d4aa284`, the same write in a nested function of a named handler also
passes; a direct handler write is rejected. This differs from immutable
value parameters: the captured binding explicitly declares a read-only
reference.

`honki/check/places.honk`'s `read_only_path` examines local scopes for an
identifier but does not recover an `R_UPVAL`'s captured scope. Preserve the
capture's read-only provenance and add ordinary-function and handler
rejections with writable-reference counterparts.
