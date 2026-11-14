# `optional_reference_array_elements` does not show the place is bound

`tests/codegen/optional_reference_array_elements.honk` claims that an
optional-reference element of an array literal binds the storage its
place names (`cs[1]` names that element of `cs`, §3.8). Its output,
`-1 2 1`, is the same when `cs[1]` is replaced by a separate `Cell` with
`v: 2`, or by a copy, so it does not evidence the binding. Fix: write
through `cs` after building `opt` (for example `cs[1].v = 9;` before the
print) and expect `-1 9 1`.
