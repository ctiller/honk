# `lower`'s `Program` is undefined and its name is taken

`docs/design/05.3-compiled-code-and-lower.md`: a backend is "a library
function `fn(p: const Program&) -> u8[:]`, `Program` being the checked
program's type". No section defines that type, and
`docs/design/language/11.3-programs.md` already gives `Program<p>` another
meaning: the `tracked` handle `p.build(…)` returns.

Points to settle:

* The name: rename one of the two, or make the handle and the checked
  program one family.
* What the checked program exposes to a backend written in Honk: the entry
  `Fn` and the table of definitions it reaches (§5.3, `docs/design/05-reference-semantics.md`
  §5.1), in `honki`'s representation (`honki/` types), or a form of its own.
* Whether a backend may be written outside the standard library, and what
  its `requires` may say about `p` (§5.3) when `p` is that value.

Related: `docs/findings/lower-binding-times.md`,
`docs/findings/lower-program-bindings.md`.
