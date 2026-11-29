# Checked saved relative-null guards

Run with the compiler under test (land.py runs both):

```sh
python3 honkc/opt/testdata/saved_relative_null/run.py --honkc /path/to/honkc --out /tmp/saved-relative-ir
python3 honkc/opt/testdata/saved_relative_null/run.py --native --honkc /path/to/honkc --out /tmp/saved-relative-native
```

`--baseline-honkc <compiler>` adds a byte-for-byte comparison of the none
mode's IR and behavior with another compiler's.

Use a fresh output directory and the repository memory guard. This runner has
no external package dependencies and never imports proof authority. It keeps
stdout, complete IR, compiler traces and native disassembly for review.

The three independent output oracles cover saved left/right recursive guards,
independent recursive branches with sum phis, and optional local rebinding
through present/null/other-null field values. The source shape is motivated by
bintrees/tree; these are correctness probes, not timing benchmarks.

IR runs each case in proven (-O1) and none (-O0) modes (6 runs). The
interpreter always asserts facts after be/opt, so the former fact-after mode is
the proven mode; the former fact-before mode (no be/opt) was dropped as -O0 is
the none mode. The
proven recursive cases require actual minted events, successful map
transport and consumption, absent decoded-pointer truth guards, and decoded
pointers retained as recursive arguments. Their before/after comparison is
self-contained: the same compiler's IR after be/opt at -O0, which keeps every
nullable decode, is the before. Facts aside, the -O1 IR must be it with uses
of a decode replaced by the decode's chosen (non-null) arm, each behind a
nonzero test of its offset, dead defs dropped and nothing else changed, and
no recursive call may still pass a decode. None requires no events.

Native repeats proven/none (six runs), keeps binaries and checks the same
consumption and output properties. Width/layout validation controls remain in
`../relative_null/`; these saved-local recursive cases use32-bit offsets.

`honkc/be/opt/zero_guard_test.honk` independently runs94 checks:45 behavior/trust
combinations,20 consumer forgeries,19 populated map/metadata forgeries, two
retained mixed-type cast checks, three relocated-value positives, conservative
new-phi loss, failed-producer output clearing and three invalidation checks.
Every forgery first requires an accepted real producer/map or rewrite.
