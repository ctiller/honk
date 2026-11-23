# `optional_call_flow.honk` relies on per-call narrowing into a nested function

Language §7.5 (`docs/design/language/07.5-nested-functions.md`) specifies that
optional narrowing (§3.8) into nested functions and block literals is lexical:
a nested function sees only narrowings in scope at its declaration, and every
call to it (recursive calls included) must still hold every narrowing its body
relies on.

`tests/typing/optional_call_flow.honk` (line 24: `fn use() { print(f"{opt + 1}"); }`)
declares `use` where `opt` is not narrowed and relies on per-call narrowing at
`if opt { use(); }`. Convert `optional_call_flow.honk`'s `use` case to a
rejection (keeping `tests/coverage/tcc_narrowed_capture.honk` and
`tcc_narrowed_capture_rebound.honk`), and implement lexical narrowing for
captured optionals in `honki/check/optional.honk` (and `honk0`/`honkc`).
