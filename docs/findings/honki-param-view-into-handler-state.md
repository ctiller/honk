# honki judges a parameter's view stored into handler state without its calls

`tests/lifetimes/format_slice_ref_slots.honk` has the format overload
`fn format(out: u8[>..]&, p: i64[:]&) / { Keep }` store
`Keep::kept().push(p[1..])` (41:23) into the `kept` array of a `Hold`
handler that `main` installs after declaring `nums`; every call renders
a slice of `nums` (`print(f"{ns}")`, `print(f"{h}")`). Language §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`) gives parameters
the roots of each call site, and `nums` outlives the handler's region, so
the store is valid where it is called.

`honki check` rejects it in the overload's body: "storing a reference
rooted at p, which does not outlive the destination". The judgment is
made once against the parameter, which outlives nothing the handler
holds, instead of at the calls.

Fix: as for `index_of` and relative links (`honki/check/indexing.honk`
requirements), record such a store as a requirement on the function's
calls: each gives `p` a view whose root outlives the handler state the
call reaches, or passes the requirement on to its own parameter.
