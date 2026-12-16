What a call returns out of a field of its argument (§5.2, §7.8, §9.5).

Through a recursive cycle the result stays a value read out of a field, which
never points into a grow-shrink array's elements; a slice of the array itself
does, and so does a result that may be either. Outside a cycle the argument's
own roots say what its field holds, so a `var` bound to the result conflicts
with no array it was not stored from (nonrec_*).
