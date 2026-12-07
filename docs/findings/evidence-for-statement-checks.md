# Evidence places and interpolations

`docs/design/04.7-evidence-syntax.md` makes a marked place (`a[i]⚠️`) still a
place, and `docs/design/04.8-evidence-scope.md` gives statements evidence
after their `;`. Two points remain unstated:

1. **Places.** Whether `(a[i] by { ... })` is still a place (an assignment
   target, under `&`, a mutating method's receiver), as a marked one is.
2. **Interpolations.** Whether `docs/design/language/02-lexical-structure.md`
   §2.2's brace matching counts the braces of a `by` block inside
   `f"{(a[i] by { ... })}"`.

`honkc fix-evidence` (`honkc/driver/fix_evidence_rule.honk`) still places
evidence by the earlier forms. Options for 1: a proof expression is a place
when its operand is, or only marks keep a place.
