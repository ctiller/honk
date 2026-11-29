# Which stage section defines `--admit`?

`docs/design/06-bootstrap-roadmap.md` describes `--admit` under §6.2
(`honkc`, "Admit mode": every proof treated as `by sorry`,
`runtime_check()` still checking); §6.1 is `honk0`, which erases the proof
language. `docs/design/07.1-commands.md` cites `--admit` as "stages §6.2",
while `docs/design/language/09.3-runtime-checks.md` and
`docs/design/language/10-compilation-model.md` cite it as "stages §6.1".

Question: should the language chapters cite §6.2 for `--admit` (and §6.1
only for `honk0`'s erasure), so the citations agree?
