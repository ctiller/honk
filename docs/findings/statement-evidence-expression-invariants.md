# Statement evidence on an expression statement that mutates an invariant

Proofs §4.8 (`docs/design/04.8-evidence-scope.md`) says statement evidence covers the statement's own claim or
operation, including "the type-invariant checks of what it mutates, at
the statement's end". honki, honkc and honk0 reject statement evidence on
every expression statement while parsing ("statement evidence covers no
obligation of a declaration or expression statement"). An expression
statement can still mutate a value whose type has an invariant:

```honk
mutate(&s); by runtime_check()   // s: a struct with an invariant
```

Question: does an expression statement's statement evidence cover the
invariant checks of what it mutates, so that this is accepted? No case
covers it yet.
