# honki does not pause a thread at sleep_ms

Targets §5.1 pauses a thread at `sleep_ms`; in `honki` an unhandled
`Clock::sleep_ms` is not defined yet (exit 2), and a handled one does not
pause: a worker printed before `main`, though `main` could continue and
comes first. Fix: pause there.
