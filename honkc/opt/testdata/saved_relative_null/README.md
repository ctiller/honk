# Checked saved relative-null guards

Run with a candidate compiler and the exact source-base compiler:

```sh
python3 honkc/opt/testdata/saved_relative_null/run.py --honkc /path/to/candidate --baseline-honkc /path/to/baseline --out /tmp/saved-relative-ir
python3 honkc/opt/testdata/saved_relative_null/run.py --native --honkc /path/to/candidate --baseline-honkc /path/to/baseline --out /tmp/saved-relative-native
```

Use a fresh output directory and the repository memory guard. This runner has
no external package dependencies and never imports proof authority. It keeps
stdout, complete IR, compiler traces and native disassembly for review.

The three independent output oracles cover saved left/right recursive guards,
independent recursive branches with sum phis, and optional local rebinding
through present/null/other-null field values. The source shape is motivated by
bintrees/tree; these are correctness probes, not timing benchmarks.

IR runs each case in proven, none, fact-before and fact-after modes (12 runs).
The documented fact-before mode disables optimization, so it requires one
unoptimized dump and checks behavior/facts without claiming consumption. The
proven/after recursive cases require actual minted events, successful map
transport and consumption, absent decoded-pointer truth guards, and decoded
pointers retained as recursive arguments. None requires byte-exact pre/post IR
and behavior against the supplied baseline, with no events.

Native repeats proven/none (six runs), keeps binaries and checks the same
consumption and output properties. Width/layout validation controls remain in
`../relative_null/`; these saved-local recursive cases use32-bit offsets.

`honkc/be/opt/zero_guard_test.honk` independently runs94 checks:45 behavior/trust
combinations,20 consumer forgeries,19 populated map/metadata forgeries, two
retained mixed-type cast checks, three relocated-value positives, conservative
new-phi loss, failed-producer output clearing and three invalidation checks.
Every forgery first requires an accepted real producer/map or rewrite.
