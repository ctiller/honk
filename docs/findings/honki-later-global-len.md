# A later string global's `.len`

`docs/design/language/03.3-the-array-family.md` makes a string global's `.len` known without running code,
yet all three implementations (`honki/check/expr.honk` included) reject `let N = S.len;` before
`let S = "abc";` (honki: "may be used before it is assigned").
