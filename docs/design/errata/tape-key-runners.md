# The compilers' runners reject the tape key

docs/rules/testing.md lists a `tape` key that compilers ignore, but
`honk0 test` and `honkc test` reject a case declaring `tape: [1, 2]` as a
front-matter error, which no baseline can excuse.
`threads-tape-unimplemented.md` also still cites targets §5.1 for §5.5.
Fix: parse and ignore `tape` in both compilers, and update that citation.
