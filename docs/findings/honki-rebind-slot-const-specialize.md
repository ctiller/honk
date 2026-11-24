# `honki` misses `note_store` on `rebind_slot` (`b.r .= r;`, `arr[0] .= r;`) for specializing parameters (§9.5)

In `honki/check/rebind.honk` (`rebind_slot`, line 311), rebinding a struct field
or array element slot (`b.r .= r;` or `arr[0] .= r;`) to a specializing `T&` or
`T&?` parameter does not call `note_store`, so `judge_constness` does not reject
calling the function with read-only (`const`) storage even though the caller can
subsequently mutate through the slot.

Fix: record the slot store via `note_store` in `rebind_slot` (`honki/check/rebind.honk`)
and add a rejection test under `tests/errors_tc/`.
