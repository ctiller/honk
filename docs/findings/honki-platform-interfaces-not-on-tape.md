# `honki` answers platform interfaces outside the tape

`docs/design/05.5-runs-threads-and-the-tape.md` §5.5 says `honki` provides
tape-backed handlers for `Stdio`, `Fs`, `Env` and `Process`: with no fixed
input or handler, an operation draws its outcome, status and input bytes
from the tape, a spent tape giving succeeding writes, end of input, and
`IoError.NotFound`. `docs/design/05-reference-semantics.md` §5.1 says a run
may instead be given fixed inputs (standard input, files, environment).

`honki/run/effects.honk` does neither. An unhandled `Fs` or `Process`
member ends the run as not defined yet (`OUT_UNDEFINED`), where a spent
tape should give `IoError.NotFound`. `Stdio::read_line`, `Stdio::read_in`
and `Env`'s members run the defaults `honki/platform.honk` declares, and
draw nothing from the tape. `honki::run` in `honki/honki.honk` takes no
fixed standard input, files or environment. Only the clocks and
`Random::seed` read the tape (`honki/run/platform.honk`).

So no run of `honki` reads input, and none is defined for a program that
opens a file. A consequence outside `honki`: a reference executable
(`honkc/reference/main.honk`, `honkc --backend honki`), which is `honki`
run on the program, can only write, and only when the run ends, since the
output trace is all a caller gets and it gets it from the finished state.

Options: `honki` draws these interfaces from the tape as §5.5 says, and
`honki::run` takes fixed inputs; and, for a caller that answers from the
host as the run goes, either a tape and an output sink the caller supplies
(as `Memory` is a capability a caller may handle, §5.1), or the platform
capabilities left for the caller's handlers when it installs them.
