# Check members receive zeros in the compilers

Effects §3.3 gives `range` the slice's `lo`, `hi` and the array's `len`,
and `capacity` the needed and available counts; `honk0` and `honkc` pass 0
for them (`gs[2..5]` of length 3 gives `range 0 0 0`,
tests/effects/check_member_operands.honk). Fix: pass the values §3.3 names.
