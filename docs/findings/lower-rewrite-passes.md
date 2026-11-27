# Which rewrite passes `lower` runs

`docs/design/05.3-compiled-code-and-lower.md`: calling `lower(p, target)`
"runs the rewrite passes to produce a checked program". It does not say
which passes, at which optimization level, or under which `--trust`
setting (§5.3 Rewrites, `docs/design/07.1-commands.md`).

Points to settle:

* Whether `lower` uses the command line's `-O` and `--trust` or its own
  argument, so one build can lower a shader at `-O2` and keep host code at
  `-O1`.
* Whether passes a target needs (inlining every call for SpirV, removing
  recursion, scalarizing) are rewrite passes in §5.3's sense, with the same
  obligation to keep `honki`'s outcomes, or part of the backend.
* Whether `lower`'s result may depend on facts proven about `p` (a removed
  `Check`), and so on which evidence tiers were allowed.
