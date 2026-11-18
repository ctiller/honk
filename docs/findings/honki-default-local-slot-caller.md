# honki sticks on a default's local when a smaller frame calls after a larger one was checked

`docs/design/language/07.1-declarations-and-generics.md` evaluates an
omitted parameter's default at the call. `honki/check/pdefaults.honk`
checks the default anew at each call site, so its block locals keep the
slots of whichever call site was checked last; `honki/run/call.honk`
(`push_call`) sizes the default's frame from the callee's and the current
caller's frames only. With
`fn f(a: i64, b: i64 = { let t = 10; t }) -> i64 { a + b }`,
`fn small() -> i64 { f(1) }` declared before
`fn big() -> i64 { let x1 = 1; ... let x6 = 6; ... f(x6) + f(x6 + 1) ... }`,
`print(f"{small()} {big()}")` ends `honki: stuck` (honkc and honk0 print
`11 48`); so does a global `let E = f(1);` when `main` calls `f` in a loop
("evaluating the initializer of E does not complete").

Fix: give a default's locals slots of their own, independent of the call
site (one frame layout per default), and size its frame from them.
