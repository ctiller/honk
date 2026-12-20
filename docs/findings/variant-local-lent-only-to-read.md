# Whether a lend that only reads widens an unannotated variant local

```honk
import os;
enum L { A { x: L.B }, B { y: i64 }, C { p: i64 } }
fn read(l: L&) -> i64 { return match l { A a => 1, B b => b.y, C c => c.p }; }
fn readc(l: const L&) -> i64 { return match l { A a => 1, B b => b.y, C c => c.p }; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let v = L.B { y: 3 };
    let w = L.A { x: v };      // takes v as an L.B
    print(f"{read(v)} {readc(v)} {w}");   // lends v to an L& and a const L& that only read it
}
```

What the text says: `docs/design/language/08-adts-in-use.md` (§8.2): "type
unification selects the minimum shape required by an expression's or
variable's initializers, branches, elements, and downstream uses (§4.2,
§4.4, §6.4): a single variant stays `Shape.Circle` ... when only used as
that variant, widens to `Shape` / `K[2]` when mixed with other fixed-size
variants or passed to a `Shape` / `K` consumer".
`docs/design/language/04.4-assignability.md` (§4.4) infers it "across their
initializer, assignments, mutations, and uses throughout the function".
Neither looks at what the callee does. Read so, `read(v)` and `readc(v)`
make `v` an `L`, and `L.A { x: v }` is rejected.

honki/tests/typing/variant_field_conversions.honk and
variant_field_results.honk do this and expect it to run. Main's honki prints
`3 3 A { B { 3 } }`. honkc rejects `read(v)` ("cannot pass L.B as L&") and,
alone, `readc(v)` ("cannot pass L.B as const L&"). honki now widens `v` and,
where that rejects the program and only callees that read `v` were lent it,
ends with "honki does not define this yet".

`docs/findings/adt-by-value-consumer-widening.md` asks the same of a
by-value consumer.

Question: does lending an unannotated variant local to a reference to its
enum, written without a right or as `const`, whose callee only reads it,
widen the local to the enum (§8.2 "passed to a ... consumer"), given those
two tests?
