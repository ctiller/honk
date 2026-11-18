# honki misses a loop holder's value read out before its overwrite into a multi-name or outer local

`honki/check/carried.honk` (`read_before`) finds a local of the pass read
out of a loop's holder before its whole overwrite only as a one-name,
one-initializer declaration. Language §5.1
(`docs/design/language/05.1-grow-only-arrays.md`, rule 4) rejects both
programs below at `out.clear()`, as honk0 and honkc do; honki runs them and
prints the reused storage (`ZZZZZZZZ`):

* `let w, k = words[0], 1; words = [""]; out.clear(); ... print(f"{w}{k}");`
* `var w = "";` before the loop, `w = words[0]; words = [""]; out.clear(); ... print(f"{w}");`

(each pass then stores `words[0] = out[..]`). Fix: treat any local the pass
assigns from the holder before the overwrite and names after the shrink as
still holding it; add both under `tests/errors_tc/`.
