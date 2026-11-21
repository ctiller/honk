# honki's loop-end judgment of null-declared optional stores misses two forms

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Rebinding and loops): a read before a rebinding in a loop observes both
roots. `honki/check/loopdest.honk` (`null_dest_rejudge`) judges a store
through a narrowed optional declared null, or a copy of one, against the
rebindings the loop's body makes of it. honki (main too) still accepts
two such programs, both invalid under §9.2:
1. the loop sits in a nested function and the optional `h` is captured
   from the enclosing function, which declares it null;
2. `let x = h;` is taken before `h .= &outer;` in the same pass, and the
   store through `x` comes after the rebinding.
Each needs a reject case before honki changes.
