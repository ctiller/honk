# honki's qualifier lookup misses aliases, functions and later declarations

honki accepts `geo::area()` where `geo` is hidden by a block's `type geo =
i64;`, by a block's `struct geo` declared after the use (language §11.1
puts a block's declarations in scope throughout it), or by a `type geo` or
`fn geo` at the top of the namespace in use. Fix: `type_hides` and
`decl_hides` cover aliases and functions, without `dpos < pos` for block
declarations.
