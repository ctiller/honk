# Call evidence misses an omitted argument's computation

`docs/design/language/07.1-declarations-and-generics.md` evaluates omitted
defaults at the call site. `docs/design/04.8-evidence-scope.md` lets call
evidence discharge argument-evaluation obligations. The reference instead
exits 6 (`honki: requires violated`) for:

```honk
fn bad() -> i64 requires false; { 1 }
fn f(x: i64 = bad()) {}
program main() / {} { f() by runtime_check(); }
```

Writing `f(bad()) by runtime_check()` exits 70, as the local evidence
requires. `honki/check/evidence_scope.honk` traverses written call arguments
through `node_kids`; omitted defaults are not children there. Give each
omitted argument's computation the call site's applicable evidence without
changing the callee body's evidence or calls supplying the argument.
