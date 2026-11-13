# honki's initializers and `stack(n)`

`honki::start` re-runs global initializers under the host budget, not the
program's `stack(n)`: one recursing 87,000 deep under `stack(32 MiB)`
ends "break or continue".
