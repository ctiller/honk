# Result refinement evidence through control flow is unspecified

`docs/design/04.8-evidence-scope.md` assigns obligations their innermost
applicable evidence. It does not specify which expression owns a destination
refinement when a branch or `break` supplies the result value.

For example, consider these bodies of `fn f() -> (i64 where it > 0)`:

```honk
{ (block { break 0 by {}; }) by runtime_check() }
{ block { break 0 by runtime_check(); } }
{ if true { 0 by runtime_check() } else { 1 } }
```

The destination refinement is not a refinement of the literal's type.
Does its obligation belong to the outer result expression or follow the
executed branch or break value? In the first example, that choice also
determines whether the empty inner evidence masks the outer runtime check.

Specify whether a forwarded value's own evidence or the surrounding
construct owns its destination refinement, including masked evidence and
quantifier eligibility; align the reference and acceptance cases with it.
