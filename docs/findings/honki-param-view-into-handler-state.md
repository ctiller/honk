# honki judges a parameter's view stored into its caller's handler state as static data

`tests/lifetimes/format_slice_ref_slots.honk` has the format overload
`fn format(out: u8[>..]&, p: i64[:]&) / { Keep }` store
`Keep::kept().push(p[1..])` (41:23) into the `kept` array of a `Hold`
handler that `main` installs after declaring `nums`; every call renders
a slice of `nums` (`print(f"{ns}")`, `print(f"{h}")`). Language §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`) gives parameters
the roots of each call site, and `nums` outlives the handler's region, so
the store is valid where it is called.

`honki check` rejects it at 41:23: "storing a reference rooted at p, which
does not outlive the destination". No `Keep` instance is installed in the
overload's body, so `perform_root` (`honki/check/capstate.honk`) names no
state and `owner` (`honki/check/roots.honk`) roots the perform's result as
static data; nothing rooted at a parameter outlives that. The same holds
for a plain function: `fn keep(p: i64[:]) / { Keep } {
Keep::kept().push(p[1..]); }`, called as `keep(nums[..])` inside `with
Hold([])` with `nums` declared before it, is rejected at the push, while
the same push written in `main` is accepted.

Missing, both parts together (a root alone would let a call give storage
that dies before the instance): a root for the state of an instance
the caller installs, inside the callee; and a store of a parameter's view
there recorded as a requirement on the function's calls (each gives
storage that outlives the instance it reaches there, or passes it on to its
own parameter), counting calls an interpolated literal makes of a format
overload, as `honki/check/statestore.honk` records them (`ksites`,
`fstr_kept`) for a handler member storing its parameter.
