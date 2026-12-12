# `honki` answers platform interfaces outside the tape

`docs/design/05.5-runs-threads-and-the-tape.md` §5.5 says `honki` provides
tape-backed handlers for `Stdio`, `Fs`, `Env` and `Process`: with no fixed
input or handler, an operation draws its outcome, status and input bytes
from the tape, a spent tape giving succeeding writes, end of input, and
`IoError.NotFound`. `docs/design/05-reference-semantics.md` §5.1 says a run
may instead be given fixed inputs (standard input, files, environment).

With no host (`honki/run/host.honk`, as in `honki::run`), `honki` does
neither. An `Fs` or `Process` member no handler answers ends the run as not
defined yet once its arguments are evaluated (`honki/run/hostcall.honk`),
where a spent tape should give `IoError.NotFound`. `Stdio::read_line`, `Stdio::read_in` and `Env`'s
members always meet the end of input and an empty environment, and draw
nothing from the tape. `honki::run` in `honki/honki.honk` takes no fixed
standard input, files or environment. Only the clocks and `Random::seed`
read the tape (`honki/run/platform.honk`).

So no run of `honki` alone reads input, and none is defined for a program
that opens a file: `tests/stdlib/stdlib_os.honk` and the other cases that
write and read files are judged only as reference executables
(`honkc/reference/main.honk`), whose host is the platform.

Options: `honki` draws these interfaces from the tape as §5.5 says, and
`honki::run` takes fixed inputs (how `Fs` reads see a run's own writes is
`docs/findings/honki-fs-written-state.md`).
