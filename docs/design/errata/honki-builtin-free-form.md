# honki accepts a built-in member called as a free function

Language §7.1 and §12 reach built-in members only by method syntax, but
`honki` accepts `push(xs, 4)` with no user `push` and runs it.
Fix: resolve a free call's name without built-in members.
