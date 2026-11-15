# generic_capability_bare_call relies on an unstated tie-break

`tests/effects/generic_capability_bare_call.honk` cites effects §3.1 for
the arguments picking among instantiations "as overloads are picked" and
for the innermost winning a tie; neither is stated there, and language §7.1
makes ties errors. Fix: state the rule in effects §3.1, ranking as
overloads do and ties going to the innermost `with`.
