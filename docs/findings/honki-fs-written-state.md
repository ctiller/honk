# Whether a run's `Fs` reads see its own writes

`docs/design/05.5-runs-threads-and-the-tape.md` §5.5 has `honki`'s `Fs`
draw its outcomes from the tape: writes succeed on a spent tape, and an
"unseeded" lookup is `IoError.NotFound`. §5.1
(`docs/design/05-reference-semantics.md`) lets a run supply fixed files
that "seed the initial state". Neither says whether a file the run itself
writes, appends, renames or deletes is then what `read_file`,
`file_exists`, `is_dir` and `list_dir` see, or whether those still draw
from the tape.

`tests/stdlib/stdlib_os.honk`, `stdlib_os_replace.honk` and
`stdlib_os_dirs.honk` read back what they wrote (`true 11 hello`, sorted
listings), which only the first reading allows; `honki` reports "not
defined by honki yet" at the first `Fs` call.

Options: the run keeps a file system, seeded by its fixed files (none in
the suite) and changed by its writes, which reads see, the tape choosing
only failures; or every `Fs` outcome comes from the tape, and these
cases' oracles do not hold of every run.
