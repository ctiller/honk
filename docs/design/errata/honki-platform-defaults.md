# honki leaves unhandled Clock, Env and Random undefined

Targets §5.1 starts both clocks at 0, draws `Random::seed` from the tape and
reads `Env` from the run's inputs when no handler is installed; `honki`
reports those members as not defined yet (`honki/run/effects.honk`). Fix:
implement them as §5.1 says.
