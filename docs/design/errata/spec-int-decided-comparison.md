# `b < 300` in spec code

Language §6.1 rejects `b < 300` for `b: u8`; proofs §4.6 makes spec
comparisons exact, so the same `assert` is valid by one and not the other.
