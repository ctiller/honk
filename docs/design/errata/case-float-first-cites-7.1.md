# `generic_float_literal_binds_first` cites §7.1

`tests/typing/generic_float_literal_binds_first.honk` cites §6.3 and §7.1
for "a float literal binds a type parameter before an integer one". §7.1
does not say it; §7.7 "Float priority" does, with this `max(1, 0.5)`
example. Fix: cite §7.7.
