/* timeit: run one program and report its wall time and peak RSS.
 *
 *   timeit REPORT SECONDS exe [args...]
 *
 * Spawns exe with this process's stdin, stdout and stderr, waits for it,
 * and writes "wall_ns maxrss_kb status" to the file REPORT: wall_ns from
 * CLOCK_MONOTONIC around the spawn and the wait, maxrss_kb from wait4's
 * ru_maxrss (the child alone, not timeit or a wrapper around it), status
 * the exit code, or 128 + the signal that ended it, or 124 when the
 * program ran past SECONDS (0: no limit) and was killed. bench/run.py runs it
 * inside each run's own capped scope, so the scope's setup is not timed. */
#define _GNU_SOURCE
#include <errno.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <signal.h>
#include <time.h>
#include <unistd.h>

extern char **environ;

static pid_t child;
static volatile sig_atomic_t expired;

static void on_alarm(int sig) {
    (void)sig;
    expired = 1;
    kill(child, SIGKILL);
}

int main(int argc, char **argv) {
    if (argc < 4) {
        fprintf(stderr, "usage: timeit REPORT SECONDS exe [args...]\n");
        return 2;
    }
    unsigned secs = (unsigned)atoi(argv[2]);
    struct timespec t0, t1;
    clock_gettime(CLOCK_MONOTONIC, &t0);
    pid_t pid;
    int rc = posix_spawn(&pid, argv[3], NULL, NULL, argv + 3, environ);
    if (rc != 0) {
        fprintf(stderr, "timeit: cannot run %s\n", argv[3]);
        return 127;
    }
    child = pid;
    signal(SIGALRM, on_alarm);
    alarm(secs);
    int st = 0;
    struct rusage ru;
    while (wait4(pid, &st, 0, &ru) < 0) {
        if (errno == EINTR)
            continue;
        perror("timeit: wait4");
        return 126;
    }
    clock_gettime(CLOCK_MONOTONIC, &t1);
    long long ns = (long long)(t1.tv_sec - t0.tv_sec) * 1000000000LL + (t1.tv_nsec - t0.tv_nsec);
    int code = expired ? 124 : WIFEXITED(st) ? WEXITSTATUS(st) : 128 + WTERMSIG(st);
    FILE *f = fopen(argv[1], "w");
    if (!f) {
        perror("timeit: report");
        return 126;
    }
    fprintf(f, "%lld %ld %d\n", ns, ru.ru_maxrss, code);
    fclose(f);
    return code;
}
