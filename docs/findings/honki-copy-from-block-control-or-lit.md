# honki misses copy roots from block `match`/`for` assignments and struct-literal tails

`docs/design/language/05.1-grow-only-arrays.md` §5.1 rule 4 and
`docs/design/language/09.2-roots-and-depth-check.md` §9.2 require a holder
initialized from a block expression to carry the roots stored into the value
returned by that block.

In `honki/check/destroot.honk`, `add_copy_roots` / `trace_block_tail` /
`scan_decl_assigns` accept three block-value forms where `honki run` reads
`99` from cleared `arr`'s reused storage (while `honk0` rejects all three):

- `let g = { var t = H { r: K }; match arr.len { 1 => { t.r .= arr[0]; }, _ => {} } t };` (`scan_decl_assigns` skips `Match`)
- `let g = { var t = H { r: K }; for i in 0..1 { t.r .= arr[0]; } t };` (`scan_decl_assigns` skips `For`/`While`/`Loop`)
- `let g = { let t = h; H { r: t.r } };` (`trace_block_tail` only traces an `Ident` tail, not a struct or array literal reading from a popped block-local)

Fix: recurse `scan_decl_assigns` into `Match`, `For`, `While`, and `Loop`,
trace popped block-locals referenced inside struct/array literal tails, and
add rejection cases for each.
