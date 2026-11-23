# honki rejects taking `&t` on a pending `var t = [];` before its first element

Language §4.2 (`docs/design/language/04.2-construction-contexts.md`) specifies
that taking `&t` on a pending `var t = [];` before its element type `T` is
fixed is valid, and mutating through that reference (`r.push(7)`) fixes `T`.

`tests/coverage/tcb_pending_ref_format.honk` exercises `var t = []; let r =
&t; r.push(7);`, which `honki` (`honki/check/pending.honk`, `pend_use`)
currently rejects at `&t`. Update `honki/check/pending.honk` to allow `&t`
and let element-supplying mutations through `r` fix `T`.
