# Which stage section defines `--admit`?

`docs/design/04-proofs-and-lean-kernel.md` cites `--admit` as "stages §6.1,
§6.2"; `docs/design/language/10.5-proof-automation.md` cites it as §6.1 only.
`docs/design/06-stages.md` lines 39-44 describe `--admit` (every proof treated
as `by sorry`, `runtime_check()` still checking) and lines 79-80 say stages 2
and 3 build honkc without it.

Question: which section is authoritative for `--admit`, and should the two
citations agree?
