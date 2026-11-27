# honki misses a format hook's shrink of what its caller stored into the value rendered

`tests/errors_tc/format_shrinks_rendered_adt_stored.honk`: `show<I: Store>(h:
H&) / { I, excl Store, Stdio }` does `h.r .= I::g();` (a view of `Store`'s
`g`) and prints `f"{h}"`, whose rendering of an `A` inside `h.r` calls
`format(out, a: A) / { excl Store }`, which resets `g`. It expects "cannot
call format, which shrinks Store.g: the interpolated literal runs it in the
middle of rendering h" (31:11). `honki check` accepts it.

`docs/design/language/05.2-grow-shrink-arrays.md`,
`docs/design/language/03.7-strings.md` (hooks run while the literal is
built) and `docs/design/03.7-capability-instances.md` (Rows: storage a row
takes exclusively is disjoint from what the parameters reach, the caller's
call being the excl use) reject the shrink: `h` refers into what `show`
itself stored there, and `I` may be the instance the bare `Store` names.

In `show<Store>` honki finds no state there: no `Store` instance
is installed in `show`'s body, so `fn_states` (`honki/check/capstate.honk`)
gives the `format` hook no state to shrink and `render_states`
(`honki/check/staterender.honk`) judges nothing there. With `show` not
generic (`/ { excl Store, Stdio }`, `Store::g()`), honki rejects `main`'s
call instead: "cannot call show: it shrinks Store.g while h is still used,
and h may refer into Store.g".

Missing: a root, inside a function, for the state of an instance its caller
installs, named for a capability type parameter (`I`) and for a bare row
capability (`Store`) of the same capability as possibly one storage, so
that a store into a parameter's storage (`h.r .= I::g()`) is a view `h`
holds when a hook run in the same body shrinks that state.
`honki-param-view-into-handler-state.md` needs the same root.
