# Two `return ... from` specialization tests still expect rejection

Language §7.9 (`docs/design/language/07.9-return-from.md`) specifies that a
recursive call path may change the enclosing specialization of a `return ...
from` target (within §7.8's instantiation bound), with each `return ... from`
reaching the innermost active invocation's specialization.

`tests/errors_tc/return_from_recursive_specialization.honk` and
`tests/errors_tc/return_from_cached_specialization.honk` currently expect
rejection (`"recursive call changes the enclosing specialization of a
long-distance return"`), whereas `honki` already accepts and runs them. Convert
both to ok cases with their expected outputs (`inner g returned 42`, etc.,
updating `honk0`/`honkc` baselines as needed).
