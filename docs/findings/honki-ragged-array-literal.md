# honki types an array literal of fixed arrays by its first element

`docs/design/language/04.2-construction-contexts.md` (§4.2): array
literals "infer the minimum shape required by their elements ... (§4.4,
§6.4)", selecting "`T[]` for variable elements"; §6.4 rule 5
(`docs/design/language/06.4-control-expressions.md`): fixed-size array
branches of different lengths widen to an owned `T[]`.

`honki check` rejects `let a = [[1], [2, 3]];` with "2 element(s) do not
fill i64[1]": `honki/check/literals.honk` takes the first element's type
as the element type. It joins literals of variable-size elements, each a
`T[]` (§4.2, §3.3), as `tests/typing/variable_size_literals.honk` needs,
only where the first is written of literals alone (checked again as the
`T[]`): `[[Txt { body: copy(s) }], [Txt { body: "bb" }, Txt { body:
"ccc" }]]` is still rejected, as are fixed ones.

Where no join happens, such literals keep a fixed type. With `Txt { body:
u8[] }` and `a = [[Txt { body: "a" }], [Txt { body: "bb" }, Txt { body:
"c" }]]`, `a == [[Txt { body: "a" }], [Txt { body: "bb" }]]` is rejected:
"== requires operands of the same type, got Txt[][2] and Txt[1][2]"; by
§4.2 both are `Txt[][2]`. `honkc run` prints `false` (and `true` for `a
==` the literal `a` was bound to, which honki also prints).

`[1, 2] == [1]` is rejected too ("got i64[2] and i64[1]"), as is `[[Txt
{ body: "a" }]] == [[Txt { body: "a" }], [Txt { body: "b" }, Txt { body:
"c" }]]` ("got Txt[1][1] and Txt[][2]"; `honkc run` prints `false`).
§4.5 compares "operands of different array kinds" as slices, and whether
`i64[2]` and `i64[1]` are of different kinds is not said.

Fix: type every literal of variable elements `T[]` (§4.2), with an ok
case comparing as above; join fixed array literal elements of different
lengths at `T[]` (each converted), with an ok case; and compare fixed
arrays of different lengths as slices per §4.5 (`[1, 2] != [1]`).
