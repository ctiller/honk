# honki checks no refinement on an assignment's destination

`docs/design/05.2-demands-through-honki.md` records a refinement of an
assignment's destination. Proofs §4.8 makes evidence on an assignment's
right side cover converting the value to that destination. honki checks
neither:

```honk
var x: i64 where it > 0 = 1;
x = n by runtime_check();   // n == 0: honki runs on (exit 40, not 70)
x = n;                      // no hole reported either
```

main's honki behaves the same; the stage-2 change did not cause this.
Because honki records no refinement for a local after its declaration, it
cannot tell `x = n by runtime_check();` (x refined, so the evidence covers
the conversion) from the same statement with x unrefined (where it covers
nothing, an error under §4.8). honki therefore accepts both. honkc judges
the unrefined case an error.

Fix: honki keeps each local's refinement, checks it at assignments
(`Check::contract` under `runtime_check()`, a hole otherwise), and judges
evidence on the right side against it.
