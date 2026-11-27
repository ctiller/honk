Run python3 run.py --honkc /path/to/compiler --out /tmp/fresh-results.
The 26 fixed semantic oracles cover borrowed holder lifetime, copied storage,
optional null, exclusive authority, whole-array borrows, and static [] at
const slice destinations. All mismatches remain failures.
