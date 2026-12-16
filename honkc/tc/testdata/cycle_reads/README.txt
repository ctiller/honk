What a call returns out of a field of its argument (§5.2, §7.8, §9.5).

Through a recursive cycle the result stays a value read out of a field, which
never points into a grow-shrink array's elements; a slice of the array itself
does, and so does a result that may be either. Outside a cycle the argument's
own roots say what its field holds (nonrec_*).

A `var` bound to such a result in a cycle, and assigned nothing else, refers
into no grow-shrink array either (var_*_ok); one the function assigns an array's
slice or element, before the shrink or on a later pass of a loop, may.

So does a `var` bound to an `if` of such reads, or to what a `return ... from`
gives its target (var_if_*, var_return_from_*): it refers into the array only
where the field does.

Still rejected though valid, `let` or `var` unless said:
- a result read through a nested function beside one read through a call
  (`gs(d)` after `gr()`), and one read through two calls (`a2(h)` returning
  `a1(h).r`);
- held over a shrink of a grow-only array in a function of a cycle, at the
  first call into the cycle: the recursive call's own result, and a `var`, not
  a `let`, bound to a call outside the cycle or directly to the field;
- held over a shrink of a grow-shrink array in a function of a cycle, at the
  shrink: the result of a call outside the cycle;
- a `var` bound to a recursive call's result: at a shrink, though it is
  assigned the array's slice (`t = o[..]`) only after the last one, and at a
  second recursive call whose result it is assigned.
