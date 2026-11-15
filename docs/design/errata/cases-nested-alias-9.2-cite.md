# Nested alias cases cite §9.2 for a read-only argument

`tests/errors_tc/alias_write_through_nested_{derived_argument,derived_binding,derived_place,local_capture,call_result,capture_result}.honk`
say "f gives it a read-only argument (§9.2)"; §9.2 says nothing of
read-only arguments, and §9.5 "Parameters and returns" does. Fix: cite
§9.5.
