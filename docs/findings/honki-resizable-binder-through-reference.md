# honki binds a resizable payload by reference through a reference field

`docs/design/language/08-adts-in-use.md` (§8.1) allows only by-value
payload binding for resizable ADTs (§4.4).
`tests/errors_tc/resizable_field_reference_binder_reject.honk` binds
`Value &m` through `h.r: E..&`, replaces `h.r` with `E.One`, then reads
`m.n`. Both compilers reject at 15:15; honki accepts and prints `0`.
Its by-value counterpart `tests/storage/resizable_field_value_binder_ok.honk`
keeps the copied payload and prints `7` in all three implementations.

`honki/check/patterns.honk` (`var_owned`) stops at a reference field
instead of judging the writable storage it names. Judge every scrutinee
whole assignment can reach, including reference fields. The same restriction
applies to `let` scrutinees, covered separately by
`docs/findings/resizable-match-let-scrutinee.md`.
