# metamorphic's rewrite limit is below the cycle rewrite's own cost

`honki/tools/metamorphic.py` gives a rewrite max(300 s, 5 x its original's
time), assuming a rewrite the specification judges alike takes comparable
time. The `cycle` rewrite of `tests/stdlib/stdlib_regex.honk` does not: back
to back, `honki check` spent 21.3 s of CPU on the original and 116.6-119.0 s
on the rewrite (5.5x); `append` took 20.8 s. Once load stretches the original
past about 55 s both attempts time out: under a 25% CPU quota the gate printed
"attempt 1: orig 89 s, cycle cut off at 446 s; attempt 2: orig 97 s, cycle
cut off at 487 s".

Candidate fixes: a slowdown factor above the slowest rewrite's ratio; a limit
from the rewrite's own unloaded time; or finding why honki takes 5x as long
on the appended uncalled `zz_rot`.
