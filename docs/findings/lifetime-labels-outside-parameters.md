# What a lifetime label means outside a parameter's type

`docs/design/language/14-grammar.md` lets any type carry a lifetime
(`type := lifetime? right? ...`), and §4.4
(`docs/design/language/04.4-assignability.md`) lets a local declaration
capture its lifetime (`var<'a> x`, `var<T, 'a> y`). But §9.7
(`docs/design/language/09.7-inferred-and-declared-rights.md`) gives labels
meaning only on parameters: shared labels and `requires` lifetime algebra
let a borrow from an `excl` parameter be stored in another parameter.
Nothing says what a captured local lifetime, or a label on a local's,
field's or result's type, constrains, nor whether a label must be bound.

`honki/check/stmt.honk` accepts a lifetime capture only where its label is
not named again in its block, and not defined yet otherwise. honki
accepts and ignores a label on a local's type, bound or not
(`let s: 'a const u8[:] = "z";`, nothing binding `'a`).

Options: (a) say what a labelled local type and a captured local lifetime
constrain (for example, that a reference typed `'a T&` does not outlive
the variable that captured `'a`), and which relations may name them;
(b) restrict labels to parameter types and drop local lifetime captures;
(c) make an unbound label an error. Each needs cases.
