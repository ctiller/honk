# `never_conversion`'s type never

`tests/typing/never_conversion.honk` says a call of `fail` "is of type
never (§7.3)"; neither §7.3 nor §6.3 has such a type, and a compiler typing
the call as `fail`'s declared `i32` passes the case by an ordinary `as! u8`.
Fix: cite §7.3's "takes any destination type" and use a destination `i32`
cannot reach.
