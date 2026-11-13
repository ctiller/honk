# Whitespace in wrong_stderr is undefined

`tests/tools/run_stderr_unicode_indented.honk` asserts a line beginning
with U+00A0 or U+000B begins with whitespace, but neither tools §7.2 nor
testing.md defines whitespace; earlier honkc read U+000C and U+3000 as
unindented where honk0 read them as indented, and the case's characters
don't separate those readings. Fix: §7.2 names the set (Unicode
White_Space, as both compilers now read it).
