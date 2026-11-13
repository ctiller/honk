# A later or string global's `.len`

Language §3.3 makes a later global's type-fixed `.len` and a string
global's `.len` known without running code; honki rejects sizes naming
them, and all three implementations reject `let N = B.len;` before them.
