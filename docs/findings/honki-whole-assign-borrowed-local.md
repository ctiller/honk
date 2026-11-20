# Whether assigning a local whole while a reference to it lives is an error

`docs/design/language/09.6-borrow-rights.md` puts a whole assignment of a
value holding a resizable array under `excl`, "exclusively";
`tests/errors_tc/construct_use_format.honk` reads that as a conflict with
a handler's live borrow (`with Sizer(&G)`, effects §3.7), and honki
rejects `G = f"..."` in that region.

`honki check` accepts the same against a local reference:
`var G: u8[>..] = []; let r .= G; G = f"x{args.len}"; print(f"{r}");`.
`honki/check/shrinks.honk` (`find_holders`) takes a reference to the whole
array as a borrow of it, not a holder of its elements (§5.1), and no rule
judges the borrow itself.

Options: a whole assignment conflicts with every live borrow of the
variable (this program then needs a reject case under `tests/` and honki
the rule); or only with holders of its elements (§5.1), and the handler
case rests on effects §3.7's region alone, which should then say so.
