# Whether a nested function's body sees the narrowing at its calls

`tests/typing/optional_call_flow.honk` declares `fn use() { print(f"{opt + 1}"); }`
where the `i64?` local `opt` is not narrowed, and expects it accepted because
every call of `use` is inside `if opt { ... }` or `while opt { ... }`.
`tests/coverage/tcc_narrowed_capture.honk` reads narrowing lexically instead:
`rec`, declared inside `if o != null`, sees `o` narrowed "at the point of
declaration" (§7.5), and `tests/coverage/tcc_narrowed_capture_rebound.honk`
then rejects a recursive call made after `rec` rebinds `o`.

`docs/design/language/03.8-references.md` says the optional narrows within
the guarded scope and that a call which may run code rebinding it un-narrows
it; `docs/design/language/07.5-nested-functions.md` says how a call assigns a
free variable but nothing of what is narrowed at a nested function's entry.
Neither says whether `use`'s body is inside the guarded scope of its calls.

Candidates:

* lexical: a nested function or block sees what is narrowed where it is
  written, and each call (a recursive one included) must find it still
  narrowed; `optional_call_flow.honk` is then a rejection;
* per call: the body is checked in each call's state, as free variables
  being hidden parameters of a function specialized per argument types
  (`docs/design/language/10-compilation-model.md` §10.2) suggests; both
  cases hold, and the question moves to a function value of it that a
  higher-order function calls after other code it was given ran.

Either way, `tests/typing/optional_recursive_calls.honk`'s block written
inside `if opt` reads `opt` narrowed while `walk` runs it; neither says
whether code `walk` was also given, run before it, may un-narrow it.
`honki/check/optional.honk` narrows a free variable in no way, not even by
the nested body's own `if` (`tests/typing/flow_scope_projection.honk`):
doing so lets `tests/errors_tc/slice_ref_store_nested_reuse.honk` through.
