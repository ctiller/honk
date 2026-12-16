# `ports`

* [Pinned oracle fetch and build (`oracles.py`)](oracles.py)

| Port | Reference | Oracle |
|---|---|---|
| [`godot`](godot/README.md) ([fingerprinter](godot/fingerprint.py)) | Godot 2D canvas subset | Godot 4.7.2 stable |
| [`zlib`](zlib/zlib.honk) ([fuzzer](zlib/fuzz_diff.honk), [bench](zlib/bench.honk)) | zlib | zlib 1.4 |
| [`digest`](digest/digest.honk) ([fuzzer](digest/fuzz_diff.honk), [bench](digest/bench.honk)) | MD5, SHA-1, SHA-2, HMAC | OpenSSL 3.5.8 |
| [`xxhash`](xxhash/xxhash.honk) ([fuzzer](xxhash/fuzz_diff.honk), [bench](xxhash/bench.honk)) | xxHash 0.8.3 | xxHash 0.8.3 |
| [`glob`](glob/glob.honk) ([fuzzer](glob/fuzz_diff.honk), [bench](glob/bench.honk)) | musl 1.2.6 `fnmatch`, `glob` | musl 1.2.6 |
| [`diff`](diff/diff.honk) ([fuzzer](diff/fuzz_diff.honk), [bench](diff/bench.honk)) | Myers 1986, POSIX `diff -u` | FreeBSD `diff`, `patch` (chimerautils 15.1.2) |
| [`time`](time/time.honk) ([fuzzer](time/fuzz_diff.honk), [bench](time/bench.honk)) | musl 1.2.6 `src/time` | musl 1.2.6 |
| [`unicode`](unicode/unicode.honk) ([fuzzer](unicode/fuzz_diff.honk), [conformance](unicode/conformance.honk), [bench](unicode/bench.honk)) | utf8proc 2.10.0 | utf8proc 2.10.0, UCD 16.0.0 tests |
