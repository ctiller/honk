# honki's hex floats in the subnormal range

honki's `hex_float` rounds twice in the subnormal range:
`0x1.0000000000001p-1075` gives 0.0 where C99 gives 5e-324 (language §2.2).
