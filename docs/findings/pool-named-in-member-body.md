# Implement `super::C` in handler member bodies and update forwarding tests

Effects §3.4 (`docs/design/03.4-handler-scope.md`) and §3.7
(`docs/design/03.7-capability-instances.md`) specify that inside a handler's
member body for capability `C`, `C::m(...)` and `C.p` name that handler's own
installation and pools, while `super::C::m(...)` and `super::C.p` name the
enclosing installation outside the `with`.

Currently `honki`, `honk0`, and `honkc` treat `C::m(...)` inside a member body
as the outer installation while `C.p` names the handler's own pool. Existing
forwarding tests `tests/effects/stdio_forward.honk` and
`tests/errors_tc/let_assign_print_inner_stdio.honk` also rely on the old
unqualified forwarding rule.

Implement `super::C::m(...)` and `super::C.p`, make `C::m(...)` and `C.p` both
name the handler's own installation inside member bodies, update those two
tests to `super::Stdio::...`, and add pool-scoping cases.
