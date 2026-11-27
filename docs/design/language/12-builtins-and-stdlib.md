# 12. Builtins and the standard library

## Built-in functions

The language defines the following built-in functions. A builtin takes
explicit type arguments only where its signature writes them (`copy<i64>(x)`
is an error):

| Function | Signature / Operation | Semantics |
|---|---|---|
| `format` | `format(out, v)` | Appends the text of `v` to `out`, any growable `u8` array; types add overloads (§3.7). |
| `abort` | `abort<T = ()>(msg: const u8[:]) -> T` | Performs `Abort::abort(msg)`, so it types as whatever its position needs (§7.1); unhandled, prints `honk runtime error: ` and the message and terminates without unwinding (§9.3, effects §3.3). |
| `native_stack_overflow_abort` | `native_stack_overflow_abort()` | Reports `native call stack overflow` without a source location and ends execution as an unhandled `Abort` does, using no capability (§9.3). |
| `exit` | `exit(code: i64)` | Terminates the process normally with the specified status code (§9.3). |
| `trim_memory` | `trim_memory() -> bool` | Asks the runtime to return the unused complete pages of the calling thread's data stacks to the operating system (§1); `false` if the request failed. It performs `Foreign` (effects §3.5). |
| `copy` | `copy(x: T) -> T` | Produces an independent value copy of `x` (§4.1). |
| `default` | `default<T>() -> T` | Returns the default value of fixed type `T`, applying declared field defaults recursively (§4.2). |
| `hardware_threads` | `hardware_threads() -> i64` | Sizing recommendation bounded by data-stack address reservations (§11.2). |
| `thread_spawn` | `thread_spawn(w, args...) -> i64` | Launches a concurrent worker thread program (§11.2). |
| `thread_spawn_contained` | `thread_spawn_contained(w, args...) -> i64` | Launches an isolated worker that catches internal aborts (§11.2). |
| `thread_wait` | `thread_wait(id) -> bool` | Blocks until worker `id` terminates (§11.2). |
| `thread_wait` | `thread_wait(id, msg) -> bool` | Waits for worker `id` and retrieves abort diagnostic into `msg` (§11.2). |
| `qput` | `qput(v: T) -> bool` | Enqueues a message into $T$'s typed queue without blocking (§11.2). |
| `qget` | `qget<T>() -> T` | Blocks until dequeuing a message from $T$'s queue (§11.2). |
| `qget` | `qget<T>(ms: i64) -> T, bool` | Timed dequeue waiting up to `ms` milliseconds (§11.2). |
| `qpoll` | `qpoll<T>() -> T, bool` | Non-blocking poll on $T$'s queue (§11.2). |
| `qlimit` | `qlimit<T>(n: i64)` | Sets maximum message limit for $T$'s queue (§11.2). |
| `to_bytes` | `to_bytes(a) -> u8[>..]` | Serializes array `a` into its image: the payload's byte length as a ULEB128 varint, then the payload, `a`'s packed layout (§13), little-endian (§3.9). |
| `to_bytes` | `to_bytes(a, out)` | Appends serialized image of `a` into growable byte array `out`. |
| `bytes_of` | `bytes_of(a) -> const u8[:]` | Read-only byte view directly exposing the element region of `a` (§3.9, §9.5). |
| `from_bytes` | `from_bytes<T[>..]>(b: u8[:]) -> T[>..], bool` | Validates binary image `b` and constructs a verified container (§9.4). |
| `embed_file` | `embed_file(path) -> const u8[:]` | Embeds the file at `path`, any constant `u8[:]` expression, relative to the source file's directory unless absolute, as static read-only data. |
| `lower` | `lower(p<...>) -> const u8[:]` | Lowers program `p` (or `p<...>`) at compile time under the `std::lower::Lower` target handler in scope (targets §5.3, §5.6). |
| `build` | `p<...>.build(args...) -> Program<p<...>>` | Copies the arguments into storage program `p` owns and reserves its stacks; failing to reserve is `Check::capacity` (§11.3). |
| `run` | `h.run()` | Consumes handle `h` and runs its program to completion on the calling thread, returning its result (§11.3). |
| `abandon` | `abandon(h)` | Releases a program handle that is never run (§11.3). |

## Array members

Array types provide built-in properties (`.len`, `.cap`) and operations that can be called via method syntax or free-function syntax (`a.push(v)` or `push(a, v)`, §7.1):

| Member | Applicable Types | Semantics |
|---|---|---|
| `.len` | All array kinds and slices | Element count (`i64`, non-negative) (§3.3). |
| `.cap` | Limited arrays (`T[..k]`, `T[..]`) | Maximum element capacity (`i64`) (§3.3). |
| `.push` | `T[..k]`, `T[..]`, `T[>..]`, `T[>..<]` | Constructs one element at the end and returns `T&` (§3.3). |
| `.append` | `T[..k]`, `T[..]`, `T[>..]`, `T[>..<]` | Appends all elements from a source array or slice (§3.3). |
| `.pop` | `T[..k]`, `T[..]`, `T[>..<]`, allowed `T[>..]` | Pops and returns the last element (§3.3, §5.1). |
| `.pop_n` | `T[..k]`, `T[..]`, `T[>..<]`, allowed `T[>..]` | Removes `n` elements from the end (§3.3, §5.1). |
| `.resize` | `T[..k]`, `T[..]`, `T[>..<]`, allowed `T[>..]` | `resize(n, v)` grows to length `n`, filling growth with `v`; `resize(n)` shrinks to `n` (§3.3). |
| `.clear` | `T[..k]`, `T[..]`, `T[>..<]`, allowed `T[>..]` | Shrinks length to zero (§3.3, §5.1). |
| `.index_of` | Fixed, limited, and resizables | Returns index of element referenced by `r` (`i64`) (§3.3). |
| `.range_index` | Contained slices | Returns starting index of slice within base array (§3.3). |
| `.check_length` | Resizables with fixed elements | Validates requested capacity without allocating (§3.3). |
| `.move_from` | Slices with fixed elements | Checked equal-length copy safe for overlapping memory (§3.3). |

## Serialization validation

`from_bytes` enforces strict validation before exposing data to Honk:
* Prefix byte length must match exactly the remaining input slice.
* Element counts, field lengths, and discriminant tags must be in range.
* Booleans must be encoded strictly as `0` or `1`.
* Varints must use canonical ULEB128 encodings without redundant zero bytes.
* Self-relative references must resolve to element starts within the payload.

Validation failure returns an empty container and `false`, preventing
unverified pointers or partial structures from escaping. So
`from_bytes<T[>..]>` whose `T` (at any depth of fields, nested arrays, or
variant payloads) holds a plain reference, a pool-relative reference, or a
self-relative reference whose pointee is neither the element type `T` nor one
of its variants, or `from_bytes<T[>..<]>` whose `T` holds a relative
reference, is a compile error. Success constructs an
independently owned copy.

## Standard library

Additional functionality resides in modules under `stdlib/` imported via
`import` (§11.1). Mathematical vectors and matrices reside in `vec`; `os`
declares the platform capabilities and offers one function over them, `print`
(effects §3.5); the prelude, which every module sees without an import,
declares `Check`, `Abort`, and `Result` (effects §3.3, §3.5); `std.lower` and
`std.gpu` declare compile-time lowering targets and shader stage types (targets
§5.3, §5.6); and `math` declares `capability Math` with pure-Honk defaults and
exact rounding functions alongside `std`'s bit counts (§12.2).

[Math and bit counts](12.2-math.md#122-math-and-bit-counts) (§12.2)
gives the results of `math`'s functions and `std`'s bit counts.
