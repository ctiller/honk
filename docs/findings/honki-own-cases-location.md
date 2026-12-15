# Where do honki's own cases belong?

`honki/tests/` holds cases in the acceptance suite's form (frontmatter,
`expect`, `stdout`, `counterpart`), run by `honki test --root honki`.
`honkc/land/land.py`'s `honki-test` check runs them beside `tests/` and
names them with the prefix `honki/tests/`. They cover honki defects: inline handlers in
generic functions (language §7.7, effects §3.1, §3.7).

`docs/rules/testing.md` describes only `tests/`. Nothing says whether a
case like these is an acceptance case, which every implementation is
judged by, or one implementation's regression case.

Differences from `tests/` that matter to the answer:

* honki's runner does not read `wrong_stdout` or `wrong_exit`: the
  negative controls these cases carry are checked by nothing yet.
* honki's runner does not check `spec` links: an unresolved one is not
  reported here, though testing.md requires every link to resolve.
* honk0 and honkc never run `honki/tests/`, so the cases say nothing about
  their behavior on the same programs.

Questions:

1. Should these cases move under `tests/` (they are language behavior, not
   honki internals), leaving `honki/tests/` empty?
2. Or should `docs/rules/testing.md` describe `honki/tests/`: what may go
   there, which keys its runner honors, and whether land.py's monotonic
   check is the only gate on them?
