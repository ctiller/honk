# honki store-summary verdicts that no case pins

Each needs a case before it is evidence:

* `honki/check/holdlocal.honk`: a function that pushes (`push`, `append`
  or `resize`) a place read out of a parameter `p` into a local array
  `loc`, and then pushes a place read out of `loc` (`loc[0]`, `loc[i].r`)
  into what another parameter refers to, stores `p`'s views there
  (language §9.5 read-back rule 2). Calls passing a destination that
  outlives what `p`'s argument holds are rejected at that push; pinned
  only for `loc.push(p.r); other.push(loc[0]);`
  (`tests/errors_tc/growshrink_slot_param_bound.honk`). Still accepted
  as on main, which §9.5 rule 2 rejects (each needs a reject case): the
  same where `loc`'s name has another binding in the function (`for loc
  in 1 { }` after the pushes), a value pushed into `loc` through a local
  (`let q = p.r; loc.push(q);`), and `loc`'s contents stored by a loop
  over it (`for c in loc { other.push(c); }`) or appended whole
  (`other.append(loc[..]);`), each printing `5` from `mine`.
* `honki/check/movestore.honk`: a callee's `dst.move_from(src)` between
  its slice parameters named directly is judged at each call by the roots the source
  argument's elements hold (§3.3, §9.2); pinned only for a generic
  `move` given `holders[..]` (`tests/errors_tc/slice_move_escape.honk`).
  Also rejected, unpinned: the source given as the array itself
  (`move(saved[..], holders)`), and the call made through a wrapper
  passing its own parameters on (`fn wrap(d, s) { mv(d, s); }`).
  Other forms are not judged, as on main (`honki-move-from-stores.md`).
