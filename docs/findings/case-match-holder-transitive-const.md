# Match-holder mutation cases conflict with transitive const

`docs/design/language/09.5-writability.md` makes by-value `for`/`match`
binders read-only origins and makes const transitive through reference loads.
`tests/codegen/fat_held.honk` nevertheless expects `bump_slot` to append
through a reference loaded from the by-value match binder:

```honk
fn bump_slot(s: Slot) {
    match s {
        Full f => { f.buf.bytes.push('$'); },
        Empty => {}
    }
}
```

The case expects `Hello!?#$` after this call. At `660f230e` it passes the
bootstrap suite; making slot loads preserve their containing path's
writability rejects the append at 28:47. The same change rejects
`tests/codegen/reordered_implicit_reference_fields.honk` at 45:13 and
`tests/codegen/root_split_params.honk` at 79:5 for matching binder writes.

These positive claims need owner resolution against §9.5. If transitive
const applies, rewrite these code-generation checks to use a writable
binding or fresh copy, and retain separate rejection coverage for the
original accesses. If these accesses are intended, the prose needs an
explicit exception. Do not preserve the old shallow-const behavior merely
to keep these cases green.
