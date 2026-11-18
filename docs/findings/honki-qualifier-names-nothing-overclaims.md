# honki: "a qualifier that names nothing" also fires for declared non-namespaces

`no_such` in `honki/check/names.honk` reports `unknown identifier: a::x` when
`declared_anywhere`, `lookup` and `find_cap` all miss `a`, commenting that the
qualifier "names nothing at all". `declared_anywhere`
(`honki/check/expr.honk`) does not count a `handler` or a bare `<{F}>`
function-value parameter, so a declared handler `Count` gives `unknown identifier: Count::bump` and a
function-value parameter `F` gives `unknown identifier: F::x`, where honki's
own `qualifier_var` style (and `honkc`) says `Count is a handler, not a
namespace`. The rejection is right (§11.1: a qualifier must mean a namespace or
capability, `docs/design/language/11.1-modules-and-globals.md#11.1`); the
comment and message are not. Fix: count those declaration forms in
`declared_anywhere`, or name the kind as `qualifier_var` does.
