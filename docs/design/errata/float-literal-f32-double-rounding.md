# A float literal at f32 rounds twice

Language §6.3 rounds each implicit conversion once to the nearest value of
its type, and counts numeric literals as implicitly converted, yet honk0,
honkc and honki read a decimal literal through f64 first:
`let c: f32 = 1.000000059604644776257986737988403547205962240695953369140625;`
prints `1.0` (bits 0x3f800000), where the literal's nearest f32 is
0x3f800001. Fix: say whether the literal or its f64 value is the operand.
