# honki suite does not yet skip out-of-scope thread and extern cases

`docs/rules/testing.md` now specifies that `honki` skips cases outside its
scope (threads, language §11.2, and a program's own `extern fn`), and fails a
full run on any `tests/baseline/honki.txt` entry for a case it does not judge.

Update `honki/driver/suite.honk` to skip out-of-scope thread/queue/extern
cases (matching `docs/design/05-reference-semantics.md` §5.1) and remove
those ~44 permanent entries from `tests/baseline/honki.txt` (29 under
`tests/threads/`, `tests/typing/const_types.honk`, `tests/syntax/namespaces.honk`,
the worker/queue cases in `tests/coverage/` and `tests/codegen/`, and the
program-extern cases `stdlib_json.honk`, `extern_symbol_deprecated.honk`,
`cga_extern_lib_void.honk`, `cga_extern_missing_library_abort.honk`).
