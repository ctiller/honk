# honki rounds an f32 literal just below the overflow tie to inf

Language §6.3 gives an f32 literal the nearest f32 to its text, but in
`honki/run/float.honk`'s `literal` the midpoint is computed infinite when
the nearest binary64 is the f32 overflow tie (2^128 - 2^103), so
`let a: f32 = 340282356779733661637539395458142568447.0;` prints `inf`
instead of `f32.max`. Fix: treat that tie explicitly.
