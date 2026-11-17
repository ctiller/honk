# The host C target doesn't declare whether mul_add fuses

`docs/design/language/12.2-math.md` rounds `mul_add` once "where the target fuses it", but
`docs/design/05-reference-semantics.md` §5.1 has no target declare it; the host C runtime fuses only under
`__FMA__` or aarch64, never under tcc. On an FMA-capable x86-64,
`mul_add(0x1.00000004p0, 0x1.fffffff8p-1, -1.0)` prints `0.0` where one
rounding gives -2^-60. Fix: the target declares it.
