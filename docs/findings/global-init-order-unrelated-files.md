# Initialization order of files that do not import each other

`docs/design/language/11.1-modules-and-globals.md` runs initializers "in
declaration order within a file, imported modules first", and makes a
read before a global's initializer runs an error. That orders a file only
after what it imports: it leaves open the order of two files neither of
which imports the other, and of files on an import cycle. Validity turns
on that order:

* root `import m.c; import m.d;`, `m/c.honk` `pub let C: i64 = D + 1;`,
  `m/d.honk` `pub let D: i64 = 7;`: `C` reads `D` before it runs in one
  order and prints `8` in the other.
* `m/a.honk` (`import m.b;`, `pub let A: i64 = B + 1;`) and `m/b.honk`
  (`import m.a;`, `pub let B: i64 = 10;`): whichever file runs first.

(`docs/design/07.2-diagnostics.md` orders diagnostics by a breadth-first
traversal of the imports; nothing makes that the initialization order.)
`honki` (`honki/load.honk` `init_fixed`) abstains where an initializer
reads a global of a file imports do not order relative to its own, taking
a file on an import cycle as ordered with no other.

Fix (undecided): state the order (e.g. a depth-first postorder of the
imports in source order, or the §7.2 traversal reversed), or make such a
read an error whatever the order; then add cases under `tests/globals/`.
