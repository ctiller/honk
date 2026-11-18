# honki abstains on a file importing one on an import cycle

`docs/design/language/11.1-modules-and-globals.md` runs initializers
"imported modules first". With root `import m.a;` and
`let R: i64 = A + 1;`, `m/a.honk` (`import .b;`, `let A: i64 = 5;`) and
`m/b.honk` (`import .a;`, `let B: i64 = 3;`), the cycle leaves only a's and
b's mutual order open: both are imported by the root, which nothing
imports, so A's initializer runs before R's and the program prints `6`
(honkc does). `honki` (`honki/load.honk` `init_fixed`) orders no pair of
files one of which is on a cycle, and exits 2: "the initializer of R
reads A, of a file whose initialization order relative to its own no
import fixes". Its comment, that for such a file "imported modules first"
contradicts itself, holds only against files on its own cycle.

Fix (undecided with `docs/findings/global-init-order-unrelated-files.md`):
if a cycle leaves only its own files unordered, fix x after y when x
reaches y and y does not reach x, and add this as a case under
`tests/globals/`; if a cycle leaves the whole order open, say so in §11.1.
