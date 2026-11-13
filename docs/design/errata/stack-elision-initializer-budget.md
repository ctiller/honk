# Stack-check elision under the initializers' budget

Language §7.8 omits `Check::stack` where a proven depth bound fits "the
program's native-stack budget", but §11.1 runs global initializers under
their own budget: with `fn depth(n) requires n >= 0 && n <= 3000 decreases
n` (a 4 KB frame), `let D = depth(3000);` and `program main ... stack(64 <<
20)`, §7.8 omits the check while §11.1 makes `Check::stack` past 8 MiB a
compile error, which honkc reports. Fix: §7.8 judges the bound against the
budget the cycle runs under.
