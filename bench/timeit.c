/* timeit: run one program and report its wall time and peak RSS.
 *
 *   timeit REPORT exe [args...]
 *
 * Spawns exe with this process's stdin, stdout and stderr, waits for it,
 * and writes "wall_ns maxrss_kb status" to the file REPORT: wall_ns from
 * CLOCK_MONOTONIC around the spawn and the wait, maxrss_kb from wait4's
 * ru_maxrss (the child alone, not timeit or a wrapper around it), status
 * the exit code, or 128 + the signal that ended it. bench/run.py runs it
 * inside each run's own capped scope, so the scope's setup is not timed. */
#define _GNU_SOURCE
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>

extern char **environ;

int main(int argc, char **argv) {
    if (argc < 3) {
        fprintf(stderr, "usage: timeit REPORT exe [args...]\n");
        return 2;
    }
    struct timespec t0, t1;
    clock_gettime(CLOCK_MONOTONIC, &t0);
    pid_t pid;
    int rc = posix_spawn(&pid, argv[2], NULL, NULL, argv + 2, environ);
    if (rc != 0) {
        fprintf(stderr, "timeit: cannot run %s\n", argv[2]);
        return 127;
    }
    int st = 0;
    struct rusage ru;
    if (wait4(pid, &st, 0, &ru) < 0) {
        perror("timeit: wait4");
        return 126;
    }
    clock_gettime(CLOCK_MONOTONIC, &t1);
    long long ns = (long long)(t1.tv_sec - t0.tv_sec) * 1000000000LL + (t1.tv_nsec - t0.tv_nsec);
    int code = WIFEXITED(st) ? WEXITSTATUS(st) : 128 + WTERMSIG(st);
    FILE *f = fopen(argv[1], "w");
    if (!f) {
        perror("timeit: report");
        return 126;
    }
    fprintf(f, "%lld %ld %d\n", ns, ru.ru_maxrss, code);
    fclose(f);
    return code;
}
