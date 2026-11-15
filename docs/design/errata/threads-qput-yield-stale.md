# honki stops pausing a thread at its second refused qput

A thread that pauses at a refused `qput` (targets §5.1) and then succeeds
keeps `th_yield` set in `honki/run/threads.honk`, so its next refused
`qput` or empty `qpoll` does not pause (observed "main took 10 / r1 true /
r2 false / main second 20"). Fix: clear `th_yield` on every completion.
