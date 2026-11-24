# honki rejects loop-before-rebind in `entryread` and accepts twice-run block swap (§5.1, §9.2)

Two cases remain open under language §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`) and §5.1
(`docs/design/language/05.1-grow-only-arrays.md`):

* **False rejection in `honki/check/entryread.honk` (§9.2)**: reading `p`
  inside a loop before the rebind (`for i in 0..2 { old = p[0..1]; } p =
  other[..]; return old;`) is rejected when `other` is later cleared
  (`(lp && rin && asgs.len > 0)` in `honki/check/entryread.honk:235`), even
  though every read precedes `p = other[..]`.
* **Unsound acceptance in block-argument tracing (§5.1)**: with
  `fn twice<{F}>() { F(); F(); }` and `twice() { old = swap_out(s, other); };`
  followed by `other.clear(); print(f"{old}");`, `honki check` accepts (and
  `honki run` reads from the cleared array) because block-argument bodies are
  not traced across calls (see `docs/findings/honki-block-arguments-untraced.md`;
  `entryread.honk` already excludes block arguments).

Fix: allow pre-rebind loops in `honki/check/entryread.honk`, trace block-argument
stores/re-entry per `docs/findings/honki-block-arguments-untraced.md`, and add
ok/reject cases under `tests/`.
