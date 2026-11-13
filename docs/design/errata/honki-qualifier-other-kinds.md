# honki's qualifier lookup sees only variables

`honki/check/names.honk`'s `qualifier_var` reports only a local, parameter
or namespace global, but language §11.1 looks up `a` in `a::x` as any
name: honki accepts `fn run<geo>(x: geo) -> i64 { geo::area() }`, a
block's `struct geo` before `geo::area()`, `fn f<std>(x: std) -> i64 {
std::last(xs) }`, and a global `let geo = 1;` beside `fn geo::area()`,
which honk0 and honkc reject. Fix: report a hiding declaration of any kind.
