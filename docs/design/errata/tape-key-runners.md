# No runner accepts the tape key yet

docs/rules/testing.md lists a `tape` key that compilers ignore, but
`honk0 test` and `honkc test` reject a case declaring `tape: [1, 2]` as a
front-matter error, and `honki run --tape 5` reads `5` as a file name.
`threads-tape-unimplemented.md` also still cites targets §5.1 for §5.5.
Fix: parse and ignore `tape` in both compilers, give `honki` its tape, and
update that citation.
