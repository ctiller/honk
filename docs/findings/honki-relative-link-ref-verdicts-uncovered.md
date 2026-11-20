# honki verdicts on `&` of a relative link element no case pins

`&` of a non-optional relative link (`links: (Cell&<u32 in
Pool.cells>)[>..]`, `cells` the pool's array, `links = [cells[1],
cells[2]]`, `cells[i].v` 100 + i) is now the plain reference it holds,
loaded, in the checker and the run, and, `in pool`, rooted at the pool's
state. `docs/design/language/03.8-references.md` (§3.8): "Taking `&` of
a reference returns the stored reference"; §3.9
(`docs/design/language/03.9-relative-references.md`): "rooted *exactly*
at `pool`". Each needs an acceptance case under `tests/`:

1. ok, printing 102, was "cannot clear links while l is still used":
   `let l = &links[1]; links.clear(); links.push(cells[3]);
   links.push(cells[0]); print(f"{l.v}");`.
2. ok, `102 2`, was ".index_of ... rooted at links": `let l =
   &links[1]; links[1] .= cells[3]; print(f"{l.v}
   {cells.index_of(l)}");`.
3. ok, was "expected a value of type Cell&<u32 in Pool.cells>, got
   Cell": `var l = &links[1]; l .= cells[0];`.
4. ok, `true 2`, was ".== needs references to the same type" and
   ".index_of takes a reference to an element of Cell[>..], got
   Cell&<u32 in Pool.cells>&": `&links[0] .== cells[1]`,
   `cells.index_of(&links[1])`; and `&t.links[0] .== t.nodes[1]` for
   self-relative `links: (Node&<u16>)[..4]`.
5. rejected, was accepted: `let l = &links[1]; Pool::cells().clear();
   print(f"{l.v}");`, "cannot clear Pool.cells while l is still used"
   (§5.1).
6. A nested `with Arena` around `c2.index_of(&links[1])` (or of a `let`
   of it), `links` live, is rejected first at the `with`, "nested
   handler for Pool while links names the outer pool" (effects §3.7),
   where main rejects at the `index_of`.
