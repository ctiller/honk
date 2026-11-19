# Sorry obligation oracle names the following line

`tests/tools/obligations_sorry_narrowing.honk` expects
`obligations_sorry_narrowing.honk:16:5: assert sorry` on stdout, but its
assertion starts at 15:5:

```honk
    assert o != null by { sorry("every caller passes a value"); };
    o
```

Line 16 is the returned `o`. `docs/design/07.5-obligations.md` places an
obligation at its originating clause, step or expression; the assertion's
position is 15:5 under `docs/design/07.2-diagnostics.md`.

On the current input, both honkc before and after the lifetime-token fix
report `15:5: assert sorry`, exit 0, and the expected summary of one sorry
obligation. The tool case fails only its stdout position.

Fix: review changing the stdout oracle from 16:5 to 15:5, retaining the
program, obligation kind, tier and summary.
