# `h.run()` of a program without `stack(n)` keeps the caller's stack

`docs/design/language/11.3-programs.md` gives a program without `stack(n)` the
target's native-stack budget. honki resets the budget only when the program
declares one (`honki/run/programs.honk`), and honkc's C and IR paths make no
stack wrapper for such a program (`honkc/cg/cg_native_stack.honk`,
`honkc/be/lower/stk.honk`), so `h.run()` runs on what remains of the caller's
stack in all three. No acceptance case distinguishes the two.
