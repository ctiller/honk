# honki renders a printed interpolated literal through a `u8[:]&` hook

`docs/design/language/03.7-strings.md` (§3.7): an interpolated literal
"constructs a fresh string", and `print(text)` writes it
(`docs/design/03.5-platform-effects.md`). `honki/check/call.honk` (print)
hands `print(f"…")`'s literal, typed `u8[:]`, to `printable`, which
treats it as a read-only temporary given to a program's `u8[:]&` hook, so
a hook writing its parameter is rejected once a literal is printed:
`tests/codegen/rendered_reference_results.honk` and
`tests/lifetimes/format_reference_pointees.honk` (both ok).

A build skipping the literal there (as `format` does), with by-value
binders (`binder_view`) and `const` slice elements made read-only in
`note_render`/`render_reach` (`honki/check/constness.honk`), keeps
`format_slice_ref_binder` and `format_slice_ref_const_slices` rejected,
but in `tests/errors_tc/`:

* accepts `format_slice_ref_match.honk` (a by-value `match` binder's
  field) and the five cases the hook's store must reject:
  `format_slice_ref_elem_store`, `_field_store`, `_var_store`,
  `_call_store`, `_ref_store`
  (`docs/findings/honki-format-hook-reference-stores.md`);
* runs `rendered_reference_results` with `P { 1, 2 }` for `P { 1, 9 }`,
  and `format_reference_pointees` with `11 21`, `100`, `Q { a } Q { a }`,
  `3`, `Inner { 30 }` and `30` for `12 22`, `101`, `Q { a } Q { b }`,
  `1`, `Inner { 300 }` and `300` (lines 27 and 29 to 33).

Fix: skip the literal, judge each hole's origin (a match binder's
fields too), carry a hook's stores to the rendering call, then hand
hooks the storage in those run cases.
