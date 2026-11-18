# Cases `honki` must run but the specification puts outside it

`docs/design/05-reference-semantics.md` §5.1 puts threads (language §11.2)
outside `honki` ("A worker's budget binds compiled code alone, threads
being outside `honki`"; "Threads (language §11.2) are outside `honki`"),
and a run calling a program's own `extern fn` outside it until the tape's
reach is designed. `docs/rules/testing.md` has `honki` judge every ok case
and run each accepted program, skipping only tool cases.

So `tests/baseline/honki.txt` lists cases `honki` can never pass as
written: the 29 under `tests/threads/` and others that start workers, such
as `tests/coverage/cga_worker_root_globals.honk` and
`tests/coverage/eff_worker_own_defaults.honk`, and those using §11.2's
queues without one, such as `tests/codegen/append_limited_queue.honk`
(`honki run` ends "not defined by honki yet"). Their entries are permanent, not a backlog.

Options: testing.md lets `honki` skip cases that need threads or a
program's own extern, as it skips tool cases (a frontmatter key or a
directory marks them); or §5.1 brings threads into `honki` (the
replay/tape design once drafted for §5.5); or such cases stay listed with
a marker that they are out of `honki`'s scope.
