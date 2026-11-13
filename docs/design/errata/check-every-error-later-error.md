# A case pins a later error tools §7.2 leaves open

`tests/tools/check_every_error.honk` requires the later error
`check_every_error.honk:24:18` in stderr, but tools §7.2 says which later
errors are found is not contract; `honki check` prints only 20:19 and
exits 1, a conforming result the case fails. Fix: §7.2 commits to which
later errors are found, or the case drops its second stderr line.
