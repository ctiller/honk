# honki's store diagnostics misname what a merged or forwarded reference points into

Both verdicts are right; the messages are not.

1. With `var s: const u8[:] = if hs.len == 0 { G[..] } else { b[..] };`
   (`G: u8[>..<]`, `b: u8[3]`), `let r = &s; let r2 = r; hs.push(K { s: r2 });`
   is rejected at 9:20 "storing a reference into G, which holds a grow-shrink
   array". `s` may be `b`'s view, so it should say "may point into G", as it
   does when `r` itself is pushed
   (`tests/errors_tc/growshrink_merged_slot_load.honk`).
2. With `fn tricky(d: (B&)[:], s: (B&)[:], x: B&) { s[0] .= x; d[0] .= s[0]; }`,
   `struct B { v: i64 }`, `s` viewing a `mid` declared inside `bx`'s block and
   `d` viewing an outer `outer`, `tricky(d, s, bx)` is rejected at 19:13 "call
   tricky stores a reference rooted at bx through its parameter s, whose
   argument may point into bo". The escaping store is through `d` into
   `outer`; `bo` holds no `B&`, and `docs/design/language/09.2-roots-and-depth-check.md`
   (Store) counts only owners "capable of holding that pointee type".

Fix: name the candidate that makes the store invalid (`honki/check/`
store diagnostics); add each message to a reject case.
