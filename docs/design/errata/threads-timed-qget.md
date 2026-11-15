# Targets §5.1 does not name the timed qget

Targets §5.1 lists `qget` among calls that stay paused until they can
complete and never mentions `qget<T>(ms)`; `honki` treats a timed `qget` on
an empty queue as `qpoll` (it yields, then returns `0 false`). Fix: name
the timed form among the calls that leave the thread runnable.
