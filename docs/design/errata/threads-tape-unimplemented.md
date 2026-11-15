# honki has no tape to pick threads by

Targets §5.1 lets the tape pick the thread that continues; `honki` takes no
tape, so only the exhausted-tape choice is observable, and the header of
`honki/check/threads.honk` still says threads are outside `honki`. Fix:
give `honki` a tape and update the comment.
