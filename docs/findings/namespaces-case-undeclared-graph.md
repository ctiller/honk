# tests/syntax/namespaces.honk names a type and a qualifier nothing declares

`tests/syntax/namespaces.honk` expects `ok`, but its pool section writes
`image::push_node<image::Graph>(1)` and `Mark<image::Graph>`, and no file
it imports declares `Graph` (`tests/syntax/ns/image.honk` declares the
capability `Nodes`, its handler `Arena`, and `push_node<G: Nodes>`); and
it calls `image::Arena::pool()`, where `Arena` is a handler, though
`docs/design/language/11.1-modules-and-globals.md` §11.1 requires the
qualifier in `a::x` to mean a namespace or a capability.

Evidence: honk0 and honkc reject the case with "unknown type:
image::Graph" (95:46). With both corrections below, honki checks the
case cleanly and runs it, printing the expected lines up to its
`thread_spawn`, which honki's run leaves not defined; honk0 and honkc
then stop earlier, at `tests/syntax/ns/image.honk:46:55` ("the element
type of this array is not known yet"), so the case needs that fixed too
for the compilers.

Fix: write `image::Nodes` for `image::Graph` and `image::Nodes::pool()`
for `image::Arena::pool()` (or declare what the case means by `Graph`),
keeping the expected output.
