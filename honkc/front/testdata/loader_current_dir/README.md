# Loader current-directory checks

`run.py` checks the existing standard prelude as a root module with relative
and absolute source/stdlib paths, including the explicit `--stdlib` option.
All twenty-four invocations must typecheck once
without ambiguous duplicate declarations. `PWD` is absent, correct, empty or
points to another existing directory; it cannot change filesystem identity.

Run from any directory with a built compiler:

```sh
python3 honkc/front/testdata/loader_current_dir/run.py --honkc /path/to/honkc --out /tmp/loader-current-dir
```

The runner uses the Python standard library and preserves per-case diagnostics.
It exercises the real compiler loader, not a reimplementation of path cleaning.
These checks cover working-directory identity; lexical `..` and symbolic-link
canonicalization remain a separate limitation of `clean_path`.
