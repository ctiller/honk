# Cases `honki` must run but the specification puts outside it

`docs/design/05-reference-semantics.md` §5.1 puts threads (language §11.2)
outside `honki` ("Threads (language §11.2) are outside `honki`"), and a run
calling a program's own `extern fn` outside it until the tape's reach is
designed. `docs/rules/testing.md` has `honki` judge every ok case and run
each accepted program, skipping only tool cases.

So `tests/baseline/honki.txt` lists ok cases `honki` can never pass as
written; `honki run` ends each "not defined by honki yet" (except
`tests/threads/thread_static_views.honk` and `tests/stdlib/stdlib_json.honk`,
rejected first in `stdlib/json/`).
Their entries are permanent, not a backlog:

* threads: the 29 under `tests/threads/`; `tests/typing/const_types.honk`;
  in `tests/coverage/`, `cga_worker_root_globals.honk`,
  `eff_worker_own_defaults.honk`, `cga_worker_globals_dispatch_format.honk`,
  `cga_worker_variable_globals.honk`, `tce_global_init_threaded_program.honk`,
  `tcf_worker_reads_holder_global.honk`,
  `tcf_worker_reads_self_relative_global.honk`; `tests/syntax/namespaces.honk`;
* §11.2's queues with no worker: `tests/codegen/append_limited_queue.honk`,
  `tests/coverage/cga_queue_resizable_forms.honk`;
* a program's own `extern fn`: `tests/stdlib/stdlib_json.honk`,
  `tests/typing/extern_symbol_deprecated.honk`,
  `tests/coverage/cga_extern_lib_void.honk`,
  `tests/coverage/cga_extern_missing_library_abort.honk`.

Options: testing.md lets `honki` skip cases that need threads or a
program's own extern, as it skips tool cases (a frontmatter key or a
directory marks them); or §5.1 brings threads into `honki` (the
replay/tape design once drafted for §5.5); or such cases stay listed with
a marker that they are out of `honki`'s scope.
