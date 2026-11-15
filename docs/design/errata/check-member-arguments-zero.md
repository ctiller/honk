# Check members receive zeros

Effects §3.3 gives `range` the slice's `lo`, `hi` and the array's `len`,
`capacity` the needed and available counts, and `convert` the source bits;
`honki`, `honk0` and `honkc` pass 0 for all of them (`gs[2..5]` of length 3
gives `range 0 0 0` in `honki`). Fix: pass the values §3.3 names.
