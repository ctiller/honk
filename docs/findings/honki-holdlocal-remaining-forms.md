# honki `holdlocal` misses four local-array relay store forms (§9.5)

`honki/check/holdlocal.honk` detects a callee that pushes a place read out of
a parameter `p` into a local array `loc` and then pushes `loc[0]` into another
parameter (language §9.5 read-back rule 2,
`docs/design/language/09.5-writability.md`), but still wrongly accepts:

* when `loc`'s name has another binding in the same function (e.g.
  `for loc in 0..1 {}` after the pushes);
* when the value is pushed into `loc` through a local (`let q = p.r;
  loc.push(q);`);
* when `loc`'s contents are stored into `other` by a loop over `loc`
  (`for c in loc { other.push(c); }`);
* when `loc`'s contents are appended whole (`other.append(loc[..]);`).

Fix: handle shadowed names, local intermediates, element-iteration loops, and
whole-slice `append` in `honki/check/holdlocal.honk`, with rejection cases
under `tests/errors_tc/`.
