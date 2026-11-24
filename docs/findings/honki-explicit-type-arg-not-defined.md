# honki abstains on qualified and global-name explicit type arguments

`docs/design/language/07.1-declarations-and-generics.md` binds an explicit
argument to a type parameter as a type, and
`docs/design/language/11.1-modules-and-globals.md` makes using a name as
another kind an error.

In `honki/check/generic.honk` (`infer_call`), with `fn call<T>() -> i64 { 0 }`,
`call<::answer>()` reports "honki does not define this yet: unknown type:
answer", as does a plain `call<answer>()` when the program declares `answer`
as a global, or anywhere as a type, namespace, capability, handler, or program.

Fix: resolve qualified names and non-type declarations (globals, namespaces,
capabilities, handlers, programs) in `honki/check/generic.honk` (`infer_call`)
so they produce the kind-mismatch diagnostic rather than abstaining, with
acceptance cases under `tests/errors_tc/`.
