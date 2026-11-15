# The clocks' advance has no limit

Targets §5.5 advances the `i64` clocks by `d + 1` and by `ms` milliseconds
with no bound; `Clock::sleep_ms(9223372036854775807); Clock::clock_ns()`
stops `honki` with its own overflow (`honki/run/platform.honk:26`, exit 70).
Fix: saturate the clocks at the `i64` maximum, in the text and in
`clock_read`.
