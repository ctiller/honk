# How `lower` runs a backend at compile time

`docs/design/05.3-compiled-code-and-lower.md` says both that `lower` covers
"any target backend compiled into the compiler" and that a backend is "a
library function" that `lower` "evaluates … to a compile-time `u8[:]`
constant". Which of these runs, and how, is open:

* (a) the backend is Honk library code that `honkc` evaluates at compile
  time, as `honki` evaluates global initializers
  (`docs/design/language/11.1-modules-and-globals.md`); (b) the backend is
  `honkc`'s own code, selected by the target; (c) both, a library backend
  for user targets and built-in ones for the named targets.
* For (a) or (c): its fuel and memory bounds, and what a failing
  `requires`, an abort, or running out of fuel is (a compile error, and at
  which position).
* Whether `lower`'s result must be the same bytes on every host, so the
  build is reproducible.
* Where `lower` may appear: in a global initializer only, or in any
  constant expression (`docs/design/language/03.3-the-array-family.md` §3.3).
