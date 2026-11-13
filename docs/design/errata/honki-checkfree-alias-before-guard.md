# honki's checkfree misses references bound before the guard

honki accepts a `verified(checkfree)` function that binds `let r = &j;`
before the guard and then calls `bump(r)` or assigns `r = 100;` inside it,
and one whose `k = 100` writes an aliased reference parameter (`at(a, &x,
&x)`); each run ends "index 100 out of bounds", and honk0 and honkc reject
all three (§10.5). Fix: a change through any reference to the local, or
through an aliased writable parameter, voids the fact.
