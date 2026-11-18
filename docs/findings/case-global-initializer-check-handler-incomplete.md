# The global initializer's Check handler omits contract

`tests/globals/global_init_with_check_ok.honk` expects `-1` from handling
division by zero in a global initializer. Its `with Check` implements
`index`, `range`, `capacity`, `overflow`, `divide`, `convert` and `stack`,
but not `contract`.

`docs/design/03.3-check-effect.md` declares all eight members, and
`docs/design/03-effects-and-lowering.md` requires a handler to implement
every member. The case is therefore invalid before its initializer can
exercise the compile-time handling required by
`docs/design/language/11.1-modules-and-globals.md`. Both compilers reject
its handler at 15:17 with `handler for Check does not implement contract`.

Fix: add a `contract(msg: const u8[:])` effect handler that unwinds, as the
other non-division members do. Keep the division input and `-1` oracle.
