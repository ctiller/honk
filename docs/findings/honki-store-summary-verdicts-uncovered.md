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
* A holder named only in a number or bool argument written before the
  lent one and passed by value to a parameter of such a type, of a call
  that shrinks what it views, is not live through the call (§2.5,
  `honki/check/exclhold.honk` in_scalar_arg): `runn(count(pool), excl tape)`
  is accepted when pool is not used after, as is a generic `n: T` given
  an i64; through an `i64&` or `const T&` parameter, after the lent
  argument, and in a `for` body (named in the next iteration, §5.1
  liveness), it stays rejected.
* A callee storing a view of its array reference parameter's storage
  into that array (`ns.push(N { next: &ns[0] })`) makes the argument
  hold views of itself (`honki/check/clsstore.honk` arr_self_view, §9.5):
  `let n = nodes[1].next; nodes.clear(); use n` is rejected after it, as
  in a loop whose next iteration reads n. A clear of an array variable
  empties its self-held views (§5.1 rule 4): `nodes[1].next .= &nodes[0];`
  in main, then a read, `nodes.clear()` and `nodes.len` is accepted; a
  `pop` there and `h.items.clear()` with `h.cur` into it stay rejected.
