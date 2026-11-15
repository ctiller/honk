# `nested_store_param_names` has no negative control

`tests/lifetimes/nested_store_param_names.honk` is a success case with no
`wrong_stdout`, `wrong_stderr` or `wrong_exit`, which testing.md requires.
Fix: add a `wrong_stdout` ending `0/lit`.
