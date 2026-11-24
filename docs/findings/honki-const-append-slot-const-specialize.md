# `honki` omits `note_store` for `const append` (`u.b == 4`) slots on specializing parameters (§9.5, §9.6)

In `honki/check/rebind.honk` (`rebind_slot`, line 315: `u.b != 4`) and
`honki/check/roslot.honk` (`ro_store`, line 25: `st.b == 0`), storing a
specializing `i64[>..]&` parameter into a `const append i64[>..]&` slot (`u.b == 4`)
does not call `note_store`. Calling `fn evil(b: Box&, r: i64[>..]&)` (where
`Box { r: const append i64[>..]& }`) with `let t: const i64[>..] = [7];` is
accepted by `honki check` and `b.r.push(99)` mutates `const` array `t`.

Fix: call `note_store` for `u.b == 4` slots and allow `ca` (`const append`
arguments) in `honki/check/constness.honk` (`first_write`) when the target slot
has `st.b == 4`, rejecting plain `const` arguments into `const append` slots.
