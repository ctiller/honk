# Stack-check elision under the initializers' budget

`docs/design/language/07.8-recursion.md` omits `Check::stack` where a proven depth bound fits "the
program's native-stack budget", but `docs/design/language/11.1-modules-and-globals.md` runs global initializers under
their own budget: with `fn depth(n) requires n >= 0 && n <= 3000 decreases
n` (a 4 KB frame), `let D = depth(3000);` and `program main ... stack(64 <<
20)`, §7.8 omits the check while §11.1 makes `Check::stack` past 8 MiB a
compile error, which honkc reports. Fix: §7.8 judges the bound against the
budget the cycle runs under.
