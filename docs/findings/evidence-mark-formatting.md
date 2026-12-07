# Formatting the evidence marks and statement evidence

`docs/design/07.7-formatting.md` gives no spacing for a mark after `]`,
`)`, or a name (`a[i]⚠️`), nor for statement evidence after `;`: its
"one space after `;`" rule would make the canonical form `n++; ⚠️`, while
`docs/design/04.7-evidence-syntax.md` writes `n++;⚠️`. A `by` placed on the
line after `;` reads as a new statement under the continuation rule.

Fix: give canonical spacing and line breaking for marks and for `; by ...`.
