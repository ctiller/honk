Static forward-global extents (§3.3, §11.1)

Run: python3 honkc/tc/testdata/global_extents/run.py --honkc PATH

Positives execute programs and check stdout: forward plain string, array/fill
literal lengths, fixed declared length despite a call initializer, and a
limited array's declared capacity. Local shadowing, changing dynamic local
lengths, and a receiver function with effects keep their runtime evaluation.
Negatives preserve declaration-order rejection for runtime call/interpolated
initializers, direct value reads, limited-array lengths, and a later alias
initializer. The cycle case preserves dependency-cycle rejection.

V14 baseline (original eight cases): later_string_ok and later_array_fill_ok
fail at unassigned receiver reads, six pass. Three added capacity/alias cases
require baseline validation by the serialized parent queue.
