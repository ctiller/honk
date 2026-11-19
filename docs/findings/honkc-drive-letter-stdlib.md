# `honkc` reads a drive-letter `--stdlib` as relative

`docs/design/07.1-commands.md` names the standard library with `--stdlib
<dir>`. On Windows, `honkc check --stdlib C:/Users/u/honk/stdlib p.honk`
(source at `10094219`), run in a directory with no `stdlib/` near it,
looks in `<cwd>/C:/Users/u/honk/stdlib/` and fails `cannot find the
module os`; `honk0` accepts the same command. The search order honkc
prints falls back to `<cwd>/stdlib/`, which hides the defect when run from
the repository. No tool case under `tests/tools/` passes an absolute
`--stdlib`; the runner has no placeholder for one. Add a `{stdlib}`
substitution (the repository's `stdlib/`, absolute) and a case
`command: ["check", "--stdlib", "{stdlib}", "{case}"]`.
