# `ports`

* [Pinned oracle fetch and build (`oracles.py`)](oracles.py)

| Port | Reference | Oracle |
|---|---|---|
| [`zlib`](zlib/zlib.honk) ([fuzzer](zlib/fuzz_diff.honk), [bench](zlib/bench.honk)) | zlib | C zlib via Python |
| [`digest`](digest/digest.honk) ([fuzzer](digest/fuzz_diff.honk), [bench](digest/bench.honk)) | MD5, SHA-1, SHA-2, HMAC | OpenSSL `libcrypto` |
| [`xxhash`](xxhash/xxhash.honk) ([fuzzer](xxhash/fuzz_diff.honk), [bench](xxhash/bench.honk)) | xxHash 0.8.3 | `libxxhash` |
| [`glob`](glob/glob.honk) ([fuzzer](glob/fuzz_diff.honk), [bench](glob/bench.honk)) | glibc `fnmatch`, `glob` | glibc |
| [`diff`](diff/diff.honk) ([fuzzer](diff/fuzz_diff.honk), [bench](diff/bench.honk)) | GNU diff, git xdiff | GNU `diff`, `patch` |
| [`time`](time/time.honk) ([fuzzer](time/fuzz_diff.honk), [bench](time/bench.honk)) | musl `src/time`, glibc `tzfile`, `strftime` | glibc |
| [`unicode`](unicode/unicode.honk) ([fuzzer](unicode/fuzz_diff.honk), [conformance](unicode/conformance.honk), [bench](unicode/bench.honk)) | utf8proc 2.10.0 | `libutf8proc`, UCD test files |
