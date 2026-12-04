# Named handler `unwind` expressions are unchecked at `with` sites in honki

`docs/design/03-effects-and-lowering.md` requires every `unwind` value in a handler member to type-check against the enclosing `with` region's type (or determine an open `never`-typed region's type).

In `honki/check/effects.honk`, `check_handler` checks each named handler once as a standalone declaration (line 553) with `region = -1`. As noted at lines 518-520, it relies on `check_with_handler` to check `unwind` against the installed region. However, while the inline arm of `check_with_handler` calls `check_member_body(..., region, e)` (line 427), the named-handler arm (lines 433-453) only checks handler arguments and never checks the handler's `unwind` values against `region` or populates `g.ctl_unwound` for line 399 (`check_with_in`). Combined with `honki/check/stmt.honk` lines 478-482 (`if g.ctl_region < 0`), incompatible `unwind` values pass type-checking and fail at runtime.

Fix: record each named handler's `unwind` expressions during `check_handler` and verify their convertibility against `region` (and track `g.ctl_unwound` for open regions) at every `with` installation site in `check_with_handler`.
