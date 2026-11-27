# Handler lifetime compiler regressions

Run these implementation tests with a built compiler:

```sh
python3 honkc/tc/testdata/handler_lifetime/run.py --honkc /path/to/honkc
honk0 run honkc/tc/handler_lifetime_test.honk
```

The source probes check owned and exclusively lent handler storage, slices in nested holders, called and cached helpers, grow-only and grow-shrink arrays, whole replacement, independent roots, and distinct installation sites. Reject cases must produce the deferred handler-storage diagnostic; an unrelated type error does not pass. The source acceptance suite remains separate.

The component test constructs provenance states directly. It checks that class-use deduplication preserves unknown provenance in both insertion orders and that unknown roots use the reached type, including revisiting a root under a different type. This covers internal states that source probes cannot select directly.
