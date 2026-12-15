# Two functions of one name and parameter types: an error where declared, or only where called?

What the spec says:

* `docs/design/language/11.1-modules-and-globals.md`: functions of one name in one scope form an overload set (§7.1).
* `docs/design/language/07.1-declarations-and-generics.md` ("Static overload resolution"): a call's candidates are ranked; "Ties are compile errors"; "the return type never participates in overload selection".
* `docs/design/04.4-demands-and-evidence.md`: an implementation must match its demand's parameter and result types; "a differing result type for the same parameter types is a compile error; differing parameter types declare a distinct overload". This covers a demand beside its implementation.

None of these says whether two ordinary functions of one name and the same parameter types are an error where the second is declared.

What the checkers do: both reject the second declaration whether or not anything calls it.

* honki: `honki/check/collectfn.honk` ("An overload of the same parameter types is a duplicate (§7.1)") reports `already declared: f`.
* honkc: `honkc/tc/tc_signature_names.honk` (`check_duplicate_top_fns`) does the same, including for capability-using functions.

```honk
import os;
fn f(x: i64) -> i64 { x }
fn f(x: i64) -> bool { x > 0 }   // honki, honkc: 3:4 already declared: f
program main(args: const u8[:][:]) / { Stdio, Foreign } { print("ok"); }
```

`docs/findings/overload-tie-accepted.md` describes the same situation (across a namespace's files) and reads it as calls that tie; it records what honkc did before it rejected such declarations.

Question: is declaring a second function of one name and the same parameter types (in one scope, or across a namespace's files) an error where it is declared, or only a call that ties between them? If it is an error where declared, what counts as the same parameter types (rights dropped, `T[]` against `T[u32]`, two aliases of one type, generic parameters)?
