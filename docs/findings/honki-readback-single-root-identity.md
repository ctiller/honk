# `honki` loses a local holder's single recorded root on return and identity

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`) and §9.5
(`docs/design/language/09.5-writability.md`) preserve a reference's exact root
when read back out of a local holder or array whose non-null stores since
initialization or its last reference-free overwrite (§5.1) all named that same
exact root, with no intervening untracked store or call that may store into it.

`honki` roots such a read in place at the holder itself (`honki/check/roots.honk`
`owner`), failing `tests/lifetimes/growshrink_slot_stores.honk` (105:14),
relative-reference stores (§3.9), §10.5 `index_of` provenance elision, and
valid returns in a function `-> i64&` taking `p: i64&` (`var arr: (i64&)[1] =
[p]; return arr[0];`, `s.push(p); return s[0];`, and `st.push(p); return if c {
st.pop() } else { p };`).

Fix: carry a read-back's root set (or an inexact mark when multiple roots or
untracked stores exist) from the holder's store records into in-place reads,
bindings, and rebindings, and add ok/reject acceptance cases.
