What a call returns out of a field of its argument (§5.2, §7.8, §9.5).

Through a recursive cycle the result stays a value read out of a field, which
never points into a grow-shrink array's elements; a slice of the array itself
does, and so does a result that may be either. Outside a cycle the argument's
own roots say what its field holds (nonrec_*).

A `var` bound to such a result in a cycle, and assigned nothing else, refers
into no grow-shrink array either (var_*_ok); one the function assigns an array's
slice or element, before the shrink or on a later pass of a loop, may.

Still rejected though valid, `let` or `var`: a result read through a nested
function beside one read through a call (`gs(d)` after `gr()`), and one read
through two calls (`a2(h)` returning `a1(h).r`). A `var`, not a `let`, that a
function of a cycle binds to a call outside it and holds over a shrink of a
grow-only array is rejected at the first call into the cycle.
