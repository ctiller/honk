# `bench`: Honk against Goose, C++ and Rust

Honk ports of the Goose benchmark suite (Goose's `bench/goose`), and a
harness that builds and times them beside Goose, C++ and Rust on this
machine.

* `honk/<name>.honk`: one port per Goose row, named after the Goose
  file (`records_var.honk` ports `records_var.goose`). `rng.honk` is the
  shared xorshift64 generator.
* `run.py`: the harness. See its docstring for the options.
* `timeit.c`: runs one program and reports its wall time and peak RSS.
  The harness builds it.
* `icount.c`: counts the user instructions a program executes, by ptrace
  single-stepping, and writes a per-address histogram (`icount <hist> <exe>`;
  run under `setarch -R` so addresses match `objdump`). Slow: use a small
  `BENCH_N`. It separates instruction count from memory and alignment
  effects, and with the histogram, instructions per operation by kind
  (stack stores and loads, register moves).
* `results.md`: the latest large-size run, its date, commit and machine
  load.

## Running

```
bench/run.py                          # every benchmark, large size
bench/run.py --only tree,lru --sizes small,large --reps 5
bench/run.py --report-only            # rewrite the report from results.json
```

The build products, outputs and `results.json` go under `target/bench`.
The harness needs `build/honkc` (see the repository's build notes), a
checkout of Goose (github.com/aardappel/goose) with its compiler built at
`build/goose` (`--goose <checkout>` or `$GOOSE_HOME`; its `bench/` holds
the Goose, C++ and Rust sources), gcc, clang, g++, clang++ (the `-20`
names where they exist) and rustc.

Each implementation is built as follows:

| row | build |
|---|---|
| `goose` (gcc, clang) | `goose -O2 --standalone -o f.c`, then `cc -O2 -DGS_STACK_RESERVE=2147483648ull f.c -pthread -lm -ldl`, as Goose's harness does |
| `cpp` (g++, clang++) | `c++ -O2 -std=c++20 -DBENCH_N=n -DVARIANT=v -pthread -lm -ldl` |
| `rust` | `rustc -O -C codegen-units=1` |
| `honk-c` | `honkc build --trust=unverified -O0` (the C path; the C compiler honkc finds) |
| `honk-x64` | `honkc build --trust=unverified --backend x64 -o <exe>` at `build`'s default level: `-O1` (proven facts) |
| `honk-x64-all` | the same at `-O2` (facts of any evidence) |
| `honk-x64-admit` | the same at `-O2` with `--admit` |

Sizes are baked in as Goose's harness does: the `// BENCH_N` line of a
Goose, Rust or Honk source is rewritten in a copy; C++ takes `-DBENCH_N`.
Builds run in parallel, under `build/cap.sh` where it exists. Timed runs run one at a time,
each in its own memory-capped systemd scope in `honk.slice`, stdin from
`/dev/null`, through `timeit` so that the scope's setup is not timed. A
row's time is the best of `--reps` runs after `--warmups` discarded ones;
a first run slower than `--slow` seconds is the measurement on its own,
and a run past `--timeout` fails the row (and skips the port's other x64
rows).

Every row of a benchmark must print the same lines: the oracle is the most
common output of the Goose and C++ rows, and a Honk or Rust row that
differs is marked BAD and left out of every comparison.

The aggregate divides the fastest row of each other language (any of its
implementations, under the named compiler) by the fastest Honk port under
a honkc configuration, per benchmark, and takes the geometric mean.

## The ports

Every Goose row of Goose's manifest is ported: sum, push, strlist,
records (variable and fixed enum), tree, interp, graph (linked and CSR),
words (open addressing and std dictionary), particles (elementwise and
per component), sexp, lru, scene, calc, bintrees, respond (DTO and
streaming) and blur (flat and row slices). Goose's experiments outside its
manifest (`blur_assert`, `calc_noerr`, `calc_noparen`, `calc_slices`,
`lru_indices`, `lru_nonopt`, `push_ref`) are not.

The ports follow the Goose sources line for line where Honk allows. They
differ where Honk does:

* **No mutable globals** (§11.1). Goose's global pools and parser state
  become main's locals passed down by reference (tree, interp, sexp,
  scene, calc: calc's cursor and node count are a `Cursor`), or a
  capability's pool members where an index or pool-relative type has to
  name the array (graph, graph_csr: `u32 in Bfs.dist` for Goose's
  `u32 in dist`; lru: `Node&<u32 in Lru.nodes>` for `Node&<u32 in pool>`).
* **No `checkfree`.** Goose's blur, graph and scene kernels carry a
  contract that no bounds check remains; Honk has none, so whether the
  checks go is up to honkc. blur_rows, graph and graph_csr keep Goose's
  length assertions as `assert ... by { runtime_check(); }`: checked once
  where Goose checks them, they are what proves the BFS loops' indexing
  (`pool[u]`, `start[u]`, `start[u + 1]`).
* **No `reusable` pool.** lru keeps a freelist of slot indices over the
  capability's grow-only pool, which is what Goose's `reusable` is. It
  also re-derives a node from its index (`nodes[nodes.index_of(f)]`)
  before unlinking it, which Goose does not pay: see
  `docs/findings/inpool-link-rebind-through-loaded-link.md`.
* **Float to integer.** Goose's `as` truncates; Honk's checks that the
  value is unchanged (§6.3), so particles and scene use `as!`.
* **Hashes.** words and words_dictionary use Honk's `std` hash where
  Goose uses Goose's; the checksums do not depend on the hash.
* Smaller spellings: no `recursive` modifier (§7.8), `program main`,
  `resize(n, v)` for Goose's `push_n`, `excl` where a callee shrinks an
  array (graph's queue, calc's text).
