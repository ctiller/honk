# No spec text forbids a recursion that changes a return-from target's specialization

`tests/errors_tc/return_from_recursive_specialization.honk` and
`tests/errors_tc/return_from_cached_specialization.honk` expect "recursive
call changes the enclosing specialization of a long-distance return":
`walk` holds `return 42 from g` with `fn g<T>(x: T, n: i64) -> T`, and is
reached from `g<i64>` and, through a recursive path, from `g<i32>`.

`docs/design/language/07.9-return-from.md` §7.9 makes the target "the
innermost active invocation" and says every function of the name has the
same result type `R` "(for a generic `f`, its specialization's, §10.2)";
§10.2 (`docs/design/language/10-compilation-model.md`) specializes a
function per capability handler, and `docs/design/language/07.8-recursion.md`
lets a recursive call reach another specialization within a bound of 16.
None of these forbids the program, nor states the message.

Evidence: `honki check` exits 0 on both; `honki run` prints
`inner g returned 42`, `g normal exit 1`, `outer g returned 1` for the
first (the innermost `g` is `g<i32>`) and `inner g returned 42`,
`outer g returned 1`, `0` for the second.

Options: §7.9 forbids a call path on which the innermost invocation of a
generic target changes specialization (then the cases stand and `honki`,
`honki/check/extent.honk`, judges it); or such paths are valid, each
reaching its innermost invocation's specialization (then the cases become
ok cases with the outputs above, once reviewed).
