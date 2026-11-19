# honki's demand spec code calls `dump` without its `requires`

`honki/demand/parser.honk` declares `fn dump(a: hast::Ast&, src: const u8[:],
m: i64, out: u8[>..]&) requires 0 <= m && m < a.modules.len;` and
`fn parse_file(...) -> i64 requires 0 <= start && start <= src.len;` with no
`ensures`. Its `spec fn roundtrips` calls `dump(a, src, m, out)` (line 39)
after only `if m < 0 { return true; }`, and `dump(b, out, m2, again)` (line
43) under `if m2 >= 0`: nothing shows `m < a.modules.len`, since
`parse_file` promises nothing about its result.

`docs/design/04-proofs-and-lean-kernel.md` §4.1: a call's `requires` is an
obligation at the call; no text exempts spec code. honkc checks it when it
walks a spec fn's body statements (added for the body's `decreases`
measure), and then rejects building honki at 39:5 and 43:18 ("failed to
prove requires at call"). To keep honki building, honkc records these
obligations in spec fn body statements as unverified and does not report
them (`spec_body` in `honkc/proof/proof_state.honk`), as before the walk
existed. honk0 erases proofs and never checks them. No acceptance case
covers a call's `requires` inside a spec fn body.

Fix (honki owner): give `parse_file` an `ensures` relating its result to
`a.modules.len` (e.g. `result < 0 || result < a.modules.len`), or guard the
calls; then honkc reports these obligations again, and a reject case with
an unmet `requires` in a spec fn body pins it.
