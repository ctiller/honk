# Definite assignment misses deferred statements at some exits

`docs/design/language/06.6-defer.md` §6.6 runs a block's deferred
statements at every exit: "normal fallthrough, `break`, `continue`,
`return`" and `return … from`. `docs/design/language/04.4-assignability.md`
§4.4: "Definite assignment requires all variables to be assigned before
read" and "An uninitialized `let` may be assigned exactly once".

honk0 and honkc check a defer's body where it is declared, and apply what
it assigns at the end of its block and at each `return` or `return …
from` leaving it (`tests/typing/defer_return_from_outer.honk`,
`tests/errors_tc/let_assign_defer_return_from.honk`). No case covers two
other paths, and both compilers get them wrong:

* A `break` or `continue` leaving the block does not apply them:

  ```honk
  var y: i64;
  loop { defer { y = 1; } break; }
  print(f"{y}");   // rejected: y may be used before it is assigned
  ```

* A defer assigning a `let` the block assigns after the `defer` is not
  judged where it runs:

  ```honk
  let y: i64;
  { defer { y = 1; } y = 2; }   // accepted: y is assigned twice
  ```

Options: add cases for both (an accept and a reject) and apply deferred
assignments at loop exits and judge them at each exit; or state in §6.6
that a deferred statement's assignments are judged where it is written.
