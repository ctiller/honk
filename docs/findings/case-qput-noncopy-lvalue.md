# A queue case passes a non-fixed local to `qput` without `copy`

`tests/threads/qpoll_zero_padded.honk` expects `ok`, and line 27 is
`qput(k);` with `let k: K.. = K.Z { m: M { ..., items: [8; 300] } };`,
where `struct M { a: u8, pad 3, b: i32, items: i64[] }`: `k` is a
variable-class lvalue.

`docs/design/language/11.2-concurrency.md` gives `qput(v: T) -> bool`, a
value-typed parameter. `docs/design/language/04.1-values-and-passing.md`
§4.1: "Non-fixed values are never copied implicitly ... At a value-typed
destination such an lvalue is an error unless it transfers a linear value
under §9.8", and "`out.push(w)` needs to be written `out.push(copy(w))`
when `w` names storage". Nothing in §11.2 exempts `qput`'s argument; the
§4.1 list "the value a `for`, `[..]` or builtin works on" names
destinations for branch constructs, not by-value builtin parameters.

honk0 and honkc both reject line 27 at 27:10 ("k is not fixed-size and is
not copied implicitly (§4.1): pass copy(k) for a copy, or bind it by
reference"); `honki check` accepts it (exit 0, no output),
and honki lists the case in its baseline.

Options: the case writes `qput(copy(k))` (the output is unchanged), but
then no case pins honki's accept of a non-fixed lvalue at `qput`, so a
reject case would be needed; or §11.2 states that `qput` takes its
argument as a builtin operand (copying an lvalue into the queue's
storage), and the case stands.
