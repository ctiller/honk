# honki rejects stdlib_os_dirs's match binding as rooted at a temporary

`tests/stdlib/stdlib_os_dirs.honk` (expect `ok`, listed in
`tests/baseline/honki.txt`) binds
`let text = match Fs::read_file(at(dir, listed)) { Ok r => copy(r.value), Err e => f"unreadable" };`
at line 97. At c286029ac `honki check` accepted the program (its run
stopping at "not defined by honki yet"); on main (84522c718) it rejects
at 97:16: "binding text to a slice rooted at a temporary, which does not
outlive it". Each arm is an owned value (a copy, an interpolated literal,
language §3.7) and the case's oracle accepts the program, so a listed
case went from an abstention to a wrong rejection, which the suite's
counts do not show. 52ca4a557 added a `Match` arm to `root` in
`honki/check/roots.honk`, a likely cause (not bisected).

Fix: root a match arm yielding an owned value at the binding; check with
this case.
