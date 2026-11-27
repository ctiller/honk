# `honki` drops single exact root on local-holder read-back

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`) specifies
that reading a reference back out of a local holder or array preserves its
exact root when every non-null store since initialization or its last
reference-free overwrite (§5.1) named that same exact root, with no intervening
untracked store or call that may store into it (§5.1).

Currently `honki` drops exactness on `last .= o.last` (popped from `var outer:
Open[>..<] = []` in `stdlib/json/tree.honk:46`); once the earlier `return ...
from parse` rejection at `stdlib/json/tree.honk:64:9` is isolated or resolved,
`honki` rejects `last.next .= node` at `stdlib/json/tree.honk:143:13` before
reaching `return c;` at `stdlib/json/tree.honk:239:13`
(`docs/findings/honki-narrowed-optional-return-root.md`), blocking
`tests/stdlib/stdlib_json.honk`, `tests/lifetimes/nested_rebind_loop.honk`, and
`tests/threads/thread_static_views.honk`. Preserve single-root exactness on
local-holder read-back in `honki` and add ok/reject acceptance cases.
