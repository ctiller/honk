# metamorphic rename can still rename a field it cannot see

`t_rename` in `honki/tools/metamorphic.py` leaves a name alone when it
is a field entry in the brace body that follows a struct, enum or union
name declared in `stdlib/**/*.honk` (or an alias of one, declared in the
file or in stdlib). It reads text only, so a brace body whose type name
it cannot map to such a declaration is not recognized, and a parameter
with the same name as a field written there is renamed.

Input:

```
import std;
fn f<T>(s: u64) { let r = T { s: s }; }
```

`t_rename` gives `fn f<T>(s_zq: u64) { let r = T { s_zq: s_zq }; }`.
Called as `f<rng>(3)`, the original passes `honki check` and the rewrite
fails it with "rng has no field s_zq", a difference the tool makes, as
with `rng { s: 7 }` in `tests/stdlib/stdlib_hash_set.honk`.

Candidate fixes, none picked: exclude every `name:` entry whose brace
follows an identifier that is not a declared local type (loses coverage
where main renamed consistently); or exclude parameters named like any
stdlib field name; or accept the gap until a case shows it.
