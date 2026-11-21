# Store-summary and liveness verdicts no acceptance case pins

Verdicts the reference checker gives that no case in `tests/` pins.
Each follows the cited text; each needs an acceptance case.

* `honki/check/storesum.honk` skips `if` conditions made only of names,
  literals, operators, field reads, indexing and slicing (§6.4). Accepted:
  `let t = if s[0] == 'g' { "a" } else { "b" }; kept.push(Fragment { text: t });`
  and `for i in 0..2 { kept.push(Fragment { text: if s.len > i { "a" } else { "b" } }); }`
  in a callee given an inner array for `s` (§9.2: static views).
  `let t = if s.len > 9 { "a" } else { s };` there stays rejected, as does
  a condition that assigns, calls or holds a block (`if ({ t = s; true }) { t }`).
