# Check::stack behind an assumed obligation

`docs/design/language/07.8-recursion.md` keeps `Check::stack` unless a proven obligation bounds the
depth ("otherwise the check stays"), while `docs/design/05.3-compiled-code-and-lower.md`, `docs/design/03.3-check-effect.md`, and
`docs/design/language/09.3-runtime-checks.md` let an obligation of any evidence remove a Check.
