# May a reference to a frame object cross to C?

A frame object is a struct whose fixed-size fields end in a resizable
container; `docs/design/language/13-c-representation.md` (§13.2) lays it
out "as a C struct embedding the tail header". Whether `S&` to such a
struct may be an `extern fn` or `export fn` parameter is not settled:

* `docs/design/language/07.10-extern-fn.md` admits `T&` "passed as a
  native pointer `T*`" for data with "fixed layouts (§13)", and bars
  "variable-class values by value", which a reference is not.
* `docs/design/language/07.11-c-exports.md` bars "resizable array
  parameters, by value or by reference" on an export, but not a struct
  that holds one.

So `export fn f(s: Shard&)` with `struct Shard { id: u32, nodes:
Node[>..] }` reads as permitted by §7.10 and §13.2 and outside §7.11's
words, while a bare `Node[>..]&` is barred. If it is permitted, the
tail's elements live on a data stack the C caller does not own (§13.2).

Question: does "fixed layout" in §7.10 include a frame object reached
by reference, and does §7.11's bar on resizable-array parameters extend
to a struct ending in one?
