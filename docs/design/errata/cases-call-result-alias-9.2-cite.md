# Two call-result alias cases cite §9.2 for a read-only argument

`tests/errors_tc/alias_write_through_call_result_{argument,place}.honk` cite
§9.2 for "a read-only argument"; §9.2 says nothing of read-only arguments,
and §9.5 "Parameters and returns" does. Fix: cite §9.5.
