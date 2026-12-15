# Which check does a stored length that overflows its length type fail?

What the spec says:

* `docs/design/language/03.3-the-array-family.md` §3.3: "Stored lengths must fit their metadata type without truncation (e.g., `T[u8]` holds at most 255 elements) … growth past it fails as growth past the array's capacity or storage does (§9.3)."
* `docs/design/language/09.3-runtime-checks.md` §9.3 lists `Check::capacity` for "limited-array capacity overflow (`push`, `append`, `resize`, local initialization, or whole assignment exceeding `.cap`)", a bad `[..cap]`, `check_length`, and a failed stack reservation. It does not name a length-type overflow, nor a resizable array growing past its storage.

What the implementations do: honki fails a push of a 256th element onto a resizable `i64[>..u8]` with `Check::capacity(256, 255)`. honkc did `Check::range` (x64, ir) or an uncatchable panic (C); branch `honkc-check-kinds` makes all backends perform `Check::capacity(need, max)`, as honki does.

Question: is a length-type overflow on an array that is not limited (`T[>..u8]`, `T[u8]`) a `Check::capacity`, as for a limited array's `.cap`, and should §9.3's `Check::capacity` entry name it?
