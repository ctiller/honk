# A later string global's `.len`

Language §3.3 makes a string global's `.len` known without running code,
yet all three implementations reject `let N = S.len;` before
`let S = "abc";` (honki: "may be used before it is assigned").
