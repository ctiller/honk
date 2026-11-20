# honki renders print's slice through a program's overload, and reports a later error first

1. `print(s)` for `s: u8[:]` (a view of `"abc"`), in a program declaring
   `fn format(o: u8[>..]&, p: u8[:]&) { o.append("Q"); }`, prints `Q`
   (`honki run`, on main too). Effects §3.5
   (`docs/design/03.5-platform-effects.md`): "`print(text)` calls
   `Stdio::write_out` once with `text`", so it prints `abc`. It needs an
   ok case.
2. Tools §7.2 (`docs/design/07.2-diagnostics.md`): "A rejected input
   reports every error the compiler finds, in source order". In `program main(...) / {} { print("x"); ...
   a.clear(); ... }` (a view of `a` used after the clear), `honki check`
   reports 6:5 "cannot clear a while v is still used" though 2:5
   "unhandled capability Stdio in call to print" comes first (honki
   reports that alone without the clear). The same with the `print` in
   an earlier `fn f(a: u8[>..]&) / {} { print("x"); }` and the shrink in
   a later function reports the later one (2:45). Main does the same.
   Reject cases with both errors are needed.
