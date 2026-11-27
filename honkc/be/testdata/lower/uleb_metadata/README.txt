ULEB metadata lowering regression checks

Run source fixtures with a compiler built from this checkout:
  python3 honkc/be/testdata/lower/uleb_metadata/run.py --compiler /absolute/path/honkc --root "$PWD" --out /tmp/uleb-source-results
The output directory must be new. The independent stdout oracles exercise C,
IR, x64 and A64, including boundary widths, nested images, reference rebinding,
checked decoding rejection and unchanged signed zigzag behavior.

Generate actual production-lowering IR, then compare both x64 allocators:
  mkdir -p build/uleb_metadata_cases
  honk0 run honkc/be/lower/uleb_metadata_test.honk -- build/uleb_metadata_cases/metadata.clif
  honk0 run honkc/be/x64/isel_test.honk -- build/uleb_metadata_cases
The generator verifies the IR and supplies 30 hand-claimed outcomes, including
10-byte unsigned values, redundant terminating headers, and live values across
helper calls. Logical exact-width slots do not establish OS guard-page coverage.

Nested serialization oracle: the three inner images occupy 1+2+130=133 bytes;
to_bytes adds ULEB128(133), two bytes, giving 135. The outer element count is
three, but the serialized prefix describes payload bytes (language section12).
