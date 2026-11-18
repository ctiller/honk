# honki does not let a namespace's `print` hide the library's

`docs/design/language/11.1-modules-and-globals.md` puts a file's namespace
ahead of the prelude, and a function set hides an outer scope's whole set.
In `namespace n;` declaring `fn print(p: P) { }`, `fn run() { print("hi"); }`
runs and prints `hi` under `honki` (`honki/check/call.honk` hands a `print`
call to `os_print` before overload selection, whatever the scope); honk0
and honkc reject it ("no matching overload for call to print").

Fix: apply the `hides_builtin` test to `print` as to `format`, and add a
reject case.
