# honki verdicts on null lets and `&` of optionals no case pins

Each program needs an acceptance case under `tests/`; `honki` now gives:

1. ok, was "does not define this yet: a relative reference whose
   location's root honki does not judge yet": `let o: Node? = null;`
   given to a self-relative link by `push`, a struct literal's field
   or `.=`. §3.9
   (`docs/design/language/03.9-relative-references.md`): "Values provably
   `null` store without root checks"; §3.8: `let` prevents rebinding.
2. ok, was ".== needs references to the same type": `&h.a .== cells[1]`
   for a plain optional field `a: Cell&?`, and `&o .== cells[1]` for an
   optional local, printing `true`; `&nodes[0].next .== nodes[1]` for a
   self-relative optional link. §3.8
   (`docs/design/language/03.8-references.md`): "Taking `&` of a
   reference returns the stored reference". Only `&` written as the
   operand is covered: `honki-reference-of-optional-let-slot.md`.
3. Relative links: see `honki-relative-link-ref-verdicts-uncovered.md`.
