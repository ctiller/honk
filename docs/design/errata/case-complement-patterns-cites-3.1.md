# `complement_constant_patterns` cites §3.1 for the width rule

`tests/typing/complement_constant_patterns.honk` cites §3.1 and §8.1 for
"a complement's bits are those of the scrutinee's width". §3.1 adapts an
untyped constant to types that fit its value, and `~4` is -5; the width
rule is §6.1's "`~c` for a constant `c >= 0` adapts to the destination
width". Fix: cite §6.1.
