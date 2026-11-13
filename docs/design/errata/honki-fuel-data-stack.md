# honki aborts past 2^25 array cells whatever its fuel

`honki/run/state.honk`'s `spend` says more fuel always suffices, but
honki's cell pool sits on its own 2 GB data-stack reservation: `var xs:
u8[>..] = []; xs.resize(34000000, 1);` aborts honki with "data stack
overflow" (exit 70) under `--fuel 100000000000`, where honk0 and honkc
print 34000000, so targets §5.2's `total` still fails above that size.
Fix: keep the pool where only fuel bounds its growth.
