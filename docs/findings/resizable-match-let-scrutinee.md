# The reference checker permits a resizable payload reference behind let

`docs/design/language/08-adts-in-use.md` §8.1 permits only by-value
payload binding for a resizable ADT. `let` does not exempt it. A payload
holding self-relative references cannot bind by value either (§3.9).

`tests/errors_tc/named_result_adt_tail_ref_reject.honk` binds `Many &m`
from the resizable `r.tail` of a `let` result. The reference checker
accepts it. `honki/check/patterns.honk` restricts its rejection to
`var_owned` scrutinees and excludes self-relative payloads.

Apply the binder restriction independently of `let` versus `var` and of
self-relative fields. The positive counterpart,
`tests/storage/named_result_adt_tail.honk`, still tests construction and
return of the named result with a resizable ADT tail, inspecting its tag
without binding the incompatible payload.
