pub const RUNTIME_OS_PROCESS: &str = r#####"
/* Process::run's default handler (stdlib/prelude.honk, effects §3.5): runs
   argv[0] with argv, argc arguments each followed by a 0 byte in argv,
   feeding it input and appending what it writes to out and err. Its exit
   status, 128 + the signal that ended it, or -1 if it did not start. */

#ifndef _WIN32
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <spawn.h>
#include <sys/wait.h>
#include <unistd.h>
#endif

/* The argc arguments packed in argv, in a buffer of their own: an array of
   argc + 1 pointers (the last NULL) and their text, freed together; NULL
   when argv does not hold argc of them. */
static char **gs_os_run_args(sl_u8 argv, int64_t argc) {
    if (argc <= 0) return NULL;
    size_t ptrs = (size_t)(argc + 1) * sizeof(char *);
    char **args = (char **)malloc(ptrs + (size_t)argv.len + 1);
    if (!args) return NULL;
    char *text = (char *)args + ptrs;
    if (argv.len > 0) gs_memcpy(text, argv.data, (size_t)argv.len);
    text[argv.len] = 0;
    int64_t k = 0, at = 0;
    while (k < argc && at < argv.len) {
        args[k++] = text + at;
        at += (int64_t)strlen(text + at) + 1;
    }
    if (k < argc) {
        free(args);
        return NULL;
    }
    args[argc] = NULL;
    return args;
}

#ifndef _WIN32
static int gs_os_cloexec_pipe(int fds[2]) {
    if (pipe(fds) != 0) return 0;
    fcntl(fds[0], F_SETFD, FD_CLOEXEC);
    fcntl(fds[1], F_SETFD, FD_CLOEXEC);
    return 1;
}

static void gs_os_close_pipe(int fds[2]) {
    if (fds[0] >= 0) close(fds[0]);
    if (fds[1] >= 0) close(fds[1]);
    fds[0] = fds[1] = -1;
}

/* Starts args with the pipes as its standard streams: its pid, or -1 if it
   did not start (an exec failure comes back on a status pipe). */
static pid_t gs_os_run_fork_start(char **args, int in_p[2], int out_p[2], int err_p[2]) {
    int st_p[2] = { -1, -1 };
    if (!gs_os_cloexec_pipe(st_p)) return -1;
    pid_t pid = fork();
    if (pid == 0) {
        dup2(in_p[0], 0);
        dup2(out_p[1], 1);
        dup2(err_p[1], 2);
        execvp(args[0], args);
        int e = errno;
        ssize_t w = write(st_p[1], &e, sizeof e);
        (void)w;
        _exit(127);
    }
    close(st_p[1]);
    st_p[1] = -1;
    int started = pid > 0;
    if (started) {
        int e;
        ssize_t n;
        do n = read(st_p[0], &e, sizeof e);
        while (n < 0 && errno == EINTR);
        started = n == 0;
    }
    gs_os_close_pipe(st_p);
    if (!started) {
        if (pid > 0) while (waitpid(pid, NULL, 0) < 0 && errno == EINTR) {}
        return -1;
    }
    return pid;
}

/* posix_spawn does not copy the caller's page tables, which fork does for
   every process a large program (a compiler) starts. glibc reports a failed
   exec as its result (since 2.24). */
#if defined(__linux__) && defined(__GLIBC__)
#if __GLIBC_PREREQ(2, 24)
#define GS_HAVE_RUN_POSIX_SPAWN 1
#endif
#endif
#if defined(GS_HAVE_RUN_POSIX_SPAWN)
extern char **environ;
static pid_t gs_os_run_start(char **args, int in_p[2], int out_p[2], int err_p[2]) {
    posix_spawn_file_actions_t actions;
    if (posix_spawn_file_actions_init(&actions) != 0) return -1;
    int e = posix_spawn_file_actions_adddup2(&actions, in_p[0], 0);
    if (!e) e = posix_spawn_file_actions_adddup2(&actions, out_p[1], 1);
    if (!e) e = posix_spawn_file_actions_adddup2(&actions, err_p[1], 2);
    pid_t pid = -1;
    if (!e) e = posix_spawnp(&pid, args[0], &actions, NULL, args, environ);
    posix_spawn_file_actions_destroy(&actions);
    /* execvp runs executable text without a shebang through the shell. */
    if (e == ENOEXEC) return gs_os_run_fork_start(args, in_p, out_p, err_p);
    return e ? -1 : pid;
}
#else
#define gs_os_run_start gs_os_run_fork_start
#endif

GS_API int64_t gs_os_run(sl_u8 argv, int64_t argc, sl_u8 input, gs_rref out, gs_rref err) {
    char **args = gs_os_run_args(argv, argc);
    if (!args) return -1;
    int in_p[2] = { -1, -1 }, out_p[2] = { -1, -1 }, err_p[2] = { -1, -1 };
    if (!gs_os_cloexec_pipe(in_p) || !gs_os_cloexec_pipe(out_p) ||
        !gs_os_cloexec_pipe(err_p)) {
        gs_os_close_pipe(in_p);
        gs_os_close_pipe(out_p);
        gs_os_close_pipe(err_p);
        free(args);
        return -1;
    }
    fflush(stdout);
    fflush(stderr);
    pid_t pid = gs_os_run_start(args, in_p, out_p, err_p);
    close(in_p[0]);
    close(out_p[1]);
    close(err_p[1]);
    in_p[0] = out_p[1] = err_p[1] = -1;
    free(args);
    if (pid < 0) {
        gs_os_close_pipe(in_p);
        gs_os_close_pipe(out_p);
        gs_os_close_pipe(err_p);
        return -1;
    }
    /* Feed input while reading both outputs, so that a child that fills
       one pipe before reading all its input cannot stall either side. A
       child that stops reading early ends the feeding, not this process. */
    void (*old_pipe)(int) = signal(SIGPIPE, SIG_IGN);
    fcntl(in_p[1], F_SETFL, fcntl(in_p[1], F_GETFL) | O_NONBLOCK);
    int64_t fed = 0;
    if (input.len == 0) {
        close(in_p[1]);
        in_p[1] = -1;
    }
    uint8_t buf[65536];
    while (in_p[1] >= 0 || out_p[0] >= 0 || err_p[0] >= 0) {
        struct pollfd fds[3];
        int nfds = 0, which[3];
        if (in_p[1] >= 0) { fds[nfds].fd = in_p[1]; fds[nfds].events = POLLOUT; which[nfds++] = 0; }
        if (out_p[0] >= 0) { fds[nfds].fd = out_p[0]; fds[nfds].events = POLLIN; which[nfds++] = 1; }
        if (err_p[0] >= 0) { fds[nfds].fd = err_p[0]; fds[nfds].events = POLLIN; which[nfds++] = 2; }
        if (poll(fds, (nfds_t)nfds, -1) < 0) {
            if (errno == EINTR) continue;
            break;
        }
        for (int i = 0; i < nfds; i++) {
            if (!fds[i].revents) continue;
            if (which[i] == 0) {
                ssize_t n = write(in_p[1], input.data + fed, (size_t)(input.len - fed));
                if (n > 0) fed += n;
                if ((n < 0 && errno != EAGAIN && errno != EINTR) || fed >= input.len) {
                    close(in_p[1]);
                    in_p[1] = -1;
                }
            } else {
                int *fd = which[i] == 1 ? &out_p[0] : &err_p[0];
                ssize_t n = read(*fd, buf, sizeof buf);
                if (n > 0) {
                    gs_bld_append(which[i] == 1 ? out : err, buf, (int64_t)n);
                } else if (n == 0 || (errno != EAGAIN && errno != EINTR)) {
                    close(*fd);
                    *fd = -1;
                }
            }
        }
    }
    signal(SIGPIPE, old_pipe);
    gs_os_close_pipe(in_p);
    gs_os_close_pipe(out_p);
    gs_os_close_pipe(err_p);
    int status = 0;
    while (waitpid(pid, &status, 0) < 0) {
        if (errno != EINTR) return -1;
    }
    if (WIFEXITED(status)) return WEXITSTATUS(status);
    if (WIFSIGNALED(status)) return 128 + WTERMSIG(status);
    return -1;
}
/* `run`'s program (tools §7.1): argv[0] with argv, sharing this process's
   standard streams. Its status as gs_os_run's, or -1 if it did not start. */
GS_API int64_t gs_os_run_inherit(sl_u8 argv, int64_t argc) {
    char **args = gs_os_run_args(argv, argc);
    if (!args) return -1;
    fflush(stdout);
    fflush(stderr);
    extern char **environ;
    pid_t pid = -1;
    int e = posix_spawnp(&pid, args[0], NULL, NULL, args, environ);
    free(args);
    if (e) return -1;
    int status = 0;
    while (waitpid(pid, &status, 0) < 0) {
        if (errno != EINTR) return -1;
    }
    if (WIFEXITED(status)) return WEXITSTATUS(status);
    if (WIFSIGNALED(status)) return 128 + WTERMSIG(status);
    return -1;
}
/* A waiter wakes poll even when a program closes both output pipes before
   exiting. No periodic waitpid polling delays short acceptance programs. */
typedef struct { pid_t pid; int error, notify; } gs_os_bounded_wait;

static void *gs_os_bounded_reap(void *arg) {
    gs_os_bounded_wait *w = (gs_os_bounded_wait *)arg;
    /* Leave the child waitable until the caller has finished signaling its
       group; its PID cannot be reused while we still need to signal it. */
    siginfo_t info;
    while (waitid(P_PID, (id_t)w->pid, &info, WEXITED | WNOWAIT) < 0) {
        if (errno != EINTR) { w->error = 1; break; }
    }
    uint8_t byte = 1;
    ssize_t n;
    do n = write(w->notify, &byte, 1); while (n < 0 && errno == EINTR);
    close(w->notify);
    return NULL;
}

/* glibc 2.29+ can set the working directory in posix_spawn's child.
   It avoids copying the compiler worker's large page tables for every native
   acceptance program. Other POSIX systems keep the fork/exec path. */
#if defined(__linux__) && defined(__GLIBC__)
#if __GLIBC_PREREQ(2, 29)
#define GS_HAVE_BOUNDED_POSIX_SPAWN 1
#endif
#endif
static pid_t gs_os_bounded_fork_start(char **args, const char *dir,
                                       int op[2], int ep[2]) {
    int sp[2] = { -1, -1 };
    if (!gs_os_cloexec_pipe(sp)) return -1;
    pid_t pid = fork();
    if (pid == 0) {
        int nullfd = open("/dev/null", O_RDONLY);
        if (nullfd >= 0 && setpgid(0, 0) == 0 &&
            (!dir[0] || chdir(dir) == 0) && dup2(nullfd, 0) >= 0 &&
            dup2(op[1], 1) >= 0 && dup2(ep[1], 2) >= 0) {
            if (nullfd > 2) close(nullfd);
            execvp(args[0], args);
        }
        int e = errno;
        ssize_t n = write(sp[1], &e, sizeof e);
        (void)n;
        _exit(127);
    }
    close(sp[1]);
    sp[1] = -1;
    int started = pid > 0;
    if (started) {
        int e;
        ssize_t n;
        do n = read(sp[0], &e, sizeof e); while (n < 0 && errno == EINTR);
        started = n == 0;
    }
    gs_os_close_pipe(sp);
    if (!started) {
        if (pid > 0) while (waitpid(pid, NULL, 0) < 0 && errno == EINTR) {}
        return -1;
    }
    return pid;
}

#if defined(GS_HAVE_BOUNDED_POSIX_SPAWN)
extern char **environ;
extern int posix_spawn_file_actions_addchdir_np(posix_spawn_file_actions_t *, const char *);
static pid_t gs_os_bounded_start(char **args, const char *dir,
                                  int op[2], int ep[2]) {
    posix_spawn_file_actions_t actions;
    posix_spawnattr_t attr;
    if (posix_spawn_file_actions_init(&actions) != 0) return -1;
    if (posix_spawnattr_init(&attr) != 0) {
        posix_spawn_file_actions_destroy(&actions);
        return -1;
    }
    int e = posix_spawnattr_setflags(&attr, POSIX_SPAWN_SETPGROUP);
    if (!e) e = posix_spawnattr_setpgroup(&attr, 0);
    if (!e) e = posix_spawn_file_actions_addopen(&actions, 0, "/dev/null", O_RDONLY, 0);
    if (!e && dir[0]) e = posix_spawn_file_actions_addchdir_np(&actions, dir);
    if (!e) e = posix_spawn_file_actions_adddup2(&actions, op[1], 1);
    if (!e) e = posix_spawn_file_actions_adddup2(&actions, ep[1], 2);
    pid_t pid = -1;
    if (!e) e = posix_spawnp(&pid, args[0], &actions, &attr, args, environ);
    posix_spawnattr_destroy(&attr);
    posix_spawn_file_actions_destroy(&actions);
    /* execvp runs executable text without a shebang through the shell. */
    if (e == ENOEXEC) return gs_os_bounded_fork_start(args, dir, op, ep);
    return e ? -1 : pid;
}
#else
#define gs_os_bounded_start gs_os_bounded_fork_start
#endif

/* Native acceptance programs have empty stdin. Bound their whole process
   group, send TERM at the deadline, then KILL after a two-second grace. */
GS_API int64_t gs_os_run_bounded(sl_u8 argv, int64_t argc, sl_u8 cwd,
                                int64_t seconds, gs_rref out, gs_rref err) {
    if (seconds <= 0 || cwd.len < 0) return -1;
    char **args = gs_os_run_args(argv, argc);
    char *dir = (char *)malloc((size_t)cwd.len + 1);
    if (!args || !dir) { free(args); free(dir); return -1; }
    if (cwd.len) gs_memcpy(dir, cwd.data, (size_t)cwd.len);
    dir[cwd.len] = 0;
    int op[2] = { -1, -1 }, ep[2] = { -1, -1 };
    int done[2] = { -1, -1 };
    if (!gs_os_cloexec_pipe(op) || !gs_os_cloexec_pipe(ep) ||
        !gs_os_cloexec_pipe(done)) {
        gs_os_close_pipe(op); gs_os_close_pipe(ep);
        gs_os_close_pipe(done);
        free(args); free(dir); return -1;
    }
    fflush(stdout); fflush(stderr);
    pid_t pid = gs_os_bounded_start(args, dir, op, ep);
    free(args); free(dir);
    close(op[1]); close(ep[1]);
    op[1] = ep[1] = -1;
    if (pid < 0) {
        gs_os_close_pipe(op); gs_os_close_pipe(ep); gs_os_close_pipe(done);
        return -1;
    }
    gs_os_bounded_wait w = { pid, 0, done[1] };
    pthread_t waiter;
    if (pthread_create(&waiter, NULL, gs_os_bounded_reap, &w) != 0) {
        kill(-pid, SIGKILL);
        kill(pid, SIGKILL);
        while (waitpid(pid, NULL, 0) < 0 && errno == EINTR) {}
        gs_os_close_pipe(op); gs_os_close_pipe(ep); gs_os_close_pipe(done);
        return -1;
    }
    int64_t now = gs_os_clock_ns();
    int64_t deadline = seconds > (INT64_MAX - now) / 1000000000 ?
        INT64_MAX : now + seconds * 1000000000;
    int timed_out = 0, failed = 0;
    uint8_t buf[65536];
    while (op[0] >= 0 || ep[0] >= 0 || done[0] >= 0) {
        int ms = -1;
        if (deadline) {
            now = gs_os_clock_ns();
            if (now >= deadline) {
                int sig = timed_out ? SIGKILL : SIGTERM;
                kill(-pid, sig);
                kill(pid, sig); /* The direct child may have left its group. */
                deadline = timed_out ? 0 : now + 2000000000;
                timed_out++;
            }
            /* An escaped descendant can keep an output pipe open after the
               direct child is gone; the grace period is still a hard bound. */
            if (timed_out > 1) break;
            if (deadline) {
                int64_t ns = deadline - now;
                int64_t left = ns / 1000000 + (ns % 1000000 != 0);
                ms = left > 2147483647 ? 2147483647 : (int)left;
            }
        }
        struct pollfd fds[3];
        int *slots[3] = { &op[0], &ep[0], &done[0] }, which[3], count = 0;
        for (int i = 0; i < 3; i++) if (*slots[i] >= 0) {
            fds[count].fd = *slots[i]; fds[count].events = POLLIN;
            which[count++] = i;
        }
        if (poll(fds, (nfds_t)count, ms) < 0) {
            if (errno == EINTR) continue;
            failed = 1; kill(-pid, SIGKILL); kill(pid, SIGKILL); break;
        }
        for (int i = 0; i < count; i++) if (fds[i].revents) {
            int k = which[i], *fd = slots[k];
            ssize_t n = read(*fd, buf, sizeof buf);
            if (n > 0 && k < 2) gs_bld_append(k == 0 ? out : err, buf, (int64_t)n);
            if (k == 2 || n == 0 || (n < 0 && errno != EINTR && errno != EAGAIN)) {
                close(*fd); *fd = -1;
            }
        }
    }
    pthread_join(waiter, NULL);
    gs_os_close_pipe(op); gs_os_close_pipe(ep);
    if (done[0] >= 0) close(done[0]);
    int status = 0;
    pid_t reaped;
    do reaped = waitpid(pid, &status, 0); while (reaped < 0 && errno == EINTR);
    if (failed || w.error || reaped < 0) return -1;
    /* GNU timeout -k 2 reports the KILL escalation as 128 + SIGKILL. */
    if (timed_out) return timed_out > 1 ? 128 + SIGKILL : 124;
    if (WIFEXITED(status)) return WEXITSTATUS(status);
    if (WIFSIGNALED(status)) return 128 + WTERMSIG(status);
    return -1;
}

/* Starts argv[0] with standard streams on /dev/null; its pid, or -1. */
GS_API int64_t gs_os_proc_start(sl_u8 argv, int64_t argc) {
    char **args = gs_os_run_args(argv, argc);
    if (!args) return -1;
    int null_r = open("/dev/null", O_RDONLY);
    int null_w = open("/dev/null", O_WRONLY);
    pid_t pid = -1;
    if (null_r >= 0 && null_w >= 0) {
        int in_p[2] = { null_r, -1 }, out_p[2] = { -1, null_w }, err_p[2] = { -1, null_w };
        pid = gs_os_run_start(args, in_p, out_p, err_p);
    }
    if (null_r >= 0) close(null_r);
    if (null_w >= 0) close(null_w);
    free(args);
    return (int64_t)pid;
}

GS_API int64_t gs_os_proc_wait(int64_t pid) {
    if (pid < 0) return -1;
    int status = 0;
    while (waitpid((pid_t)pid, &status, 0) < 0) {
        if (errno != EINTR) return -1;
    }
    if (WIFEXITED(status)) return WEXITSTATUS(status);
    if (WIFSIGNALED(status)) return 128 + WTERMSIG(status);
    return -1;
}

/* Waits for any child started by gs_os_proc_start: pid * 1024 + its status
   (as gs_os_proc_wait's), or -1 when there is none. */
GS_API int64_t gs_os_proc_wait_any(void);
GS_API int64_t gs_os_proc_wait_any(void) {
    int status = 0;
    pid_t got;
    do got = waitpid(-1, &status, 0); while (got < 0 && errno == EINTR);
    if (got < 0) return -1;
    int64_t st = -1;
    if (WIFEXITED(status)) st = WEXITSTATUS(status);
    else if (WIFSIGNALED(status)) st = 128 + WTERMSIG(status);
    if (st < 0) st = 1023;
    return (int64_t)got * 1024 + st;
}

/* The acceptance runner forks a bounded number of compiler workers only
   after every source file has been checked and the runtime object exists.
   Each worker publishes one batch executable by atomic rename. */
GS_API int64_t gs_os_worker_fork(void) {
    fflush(stdout); fflush(stderr);
    return (int64_t)fork();
}

GS_API void gs_os_worker_exit(int64_t status) { _exit((int)status); }

GS_API int64_t gs_os_worker_wait(int64_t pid) {
    int status = 0;
    pid_t got;
    do got = waitpid((pid_t)pid, &status, 0); while (got < 0 && errno == EINTR);
    if (got < 0 || !WIFEXITED(status)) return -1;
    return WEXITSTATUS(status);
}
#else
/* One argument quoted for CommandLineToArgvW's rules, appended to cmd
   (UTF-8): backslashes double only before a quote. */
static void gs_os_quote_arg(const char *a, char **cmd, size_t *len, size_t *cap) {
    size_t need = *len + 2 * strlen(a) + 4;
    if (need > *cap) {
        *cap = need * 2;
        *cmd = (char *)realloc(*cmd, *cap);
    }
    char *c = *cmd + *len;
    if (*len > 0) *c++ = ' ';
    *c++ = '"';
    for (const char *p = a;; p++) {
        size_t slashes = 0;
        while (*p == '\\') { slashes++; p++; }
        if (!*p) {
            for (size_t i = 0; i < 2 * slashes; i++) *c++ = '\\';
            break;
        }
        if (*p == '"') {
            for (size_t i = 0; i < 2 * slashes + 1; i++) *c++ = '\\';
        } else {
            for (size_t i = 0; i < slashes; i++) *c++ = '\\';
        }
        *c++ = *p;
    }
    *c++ = '"';
    *c = 0;
    *len = (size_t)(c - *cmd);
}

typedef struct { HANDLE h; sl_u8 data; } gs_os_feed;

static DWORD WINAPI gs_os_write_input(LPVOID arg) {
    gs_os_feed *j = (gs_os_feed *)arg;
    int64_t fed = 0;
    while (fed < j->data.len) {
        DWORD n = 0, want = (DWORD)(j->data.len - fed > 65536 ? 65536 : j->data.len - fed);
        if (!WriteFile(j->h, j->data.data + fed, want, &n, NULL) || !n) break;
        fed += n;
    }
    CloseHandle(j->h);
    return 0;
}

/* Only the calling thread has the registry for committing pages of the
   two data stacks. Drain at most one chunk per stream per turn so that
   neither pipe fills up while the child waits on the other. */
static int gs_os_drain_pipe(HANDLE *pipe, gs_rref dst) {
    uint8_t buf[65536];
    DWORD n = 0;
    if (!*pipe) return 0;
    if (PeekNamedPipe(*pipe, NULL, 0, NULL, &n, NULL)) {
        if (!n) return 0;
        if (n > sizeof buf) n = (DWORD)sizeof buf;
        if (ReadFile(*pipe, buf, n, &n, NULL) && n) {
            gs_bld_append(dst, buf, (int64_t)n);
            return 1;
        }
    }
    CloseHandle(*pipe);
    *pipe = NULL;
    return 0;
}

GS_API int64_t gs_os_run(sl_u8 argv, int64_t argc, sl_u8 input, gs_rref out, gs_rref err) {
    char **args = gs_os_run_args(argv, argc);
    if (!args) return -1;
    size_t len = 0, cap = 0;
    char *cmd = NULL;
    for (int64_t i = 0; i < argc; i++) gs_os_quote_arg(args[i], &cmd, &len, &cap);
    free(args);
    int wn = MultiByteToWideChar(CP_UTF8, 0, cmd, -1, NULL, 0);
    wchar_t *wcmd = wn > 0 ? (wchar_t *)malloc((size_t)wn * sizeof(wchar_t)) : NULL;
    if (!wcmd || !MultiByteToWideChar(CP_UTF8, 0, cmd, -1, wcmd, wn)) {
        free(cmd);
        free(wcmd);
        return -1;
    }
    free(cmd);
    SECURITY_ATTRIBUTES sa = { (DWORD)sizeof(SECURITY_ATTRIBUTES), NULL, TRUE };
    HANDLE in_r, in_w, out_r, out_w, err_r, err_w;
    if (!CreatePipe(&in_r, &in_w, &sa, 0)) { free(wcmd); return -1; }
    if (!CreatePipe(&out_r, &out_w, &sa, 0)) {
        CloseHandle(in_r); CloseHandle(in_w); free(wcmd); return -1;
    }
    if (!CreatePipe(&err_r, &err_w, &sa, 0)) {
        CloseHandle(in_r); CloseHandle(in_w); CloseHandle(out_r); CloseHandle(out_w);
        free(wcmd);
        return -1;
    }
    SetHandleInformation(in_w, HANDLE_FLAG_INHERIT, 0);
    SetHandleInformation(out_r, HANDLE_FLAG_INHERIT, 0);
    SetHandleInformation(err_r, HANDLE_FLAG_INHERIT, 0);
    STARTUPINFOW si;
    PROCESS_INFORMATION pi;
    memset(&si, 0, sizeof si);
    memset(&pi, 0, sizeof pi);
    si.cb = (DWORD)sizeof si;
    si.dwFlags = STARTF_USESTDHANDLES;
    si.hStdInput = in_r;
    si.hStdOutput = out_w;
    si.hStdError = err_w;
    /* A blocking write on the reader thread can deadlock with a child
       writing before it reads. Secure the writer before starting it. */
    gs_os_feed feed = { in_w, input };
    HANDLE writer = input.len > 0 ? CreateThread(NULL, 0, gs_os_write_input, &feed, 0, NULL) : NULL;
    if (!writer) CloseHandle(in_w);
    fflush(stdout);
    fflush(stderr);
    BOOL ok = (input.len == 0 || writer) &&
              CreateProcessW(NULL, wcmd, NULL, NULL, TRUE, 0, NULL, NULL, &si, &pi);
    free(wcmd);
    CloseHandle(in_r);
    CloseHandle(out_w);
    CloseHandle(err_w);
    if (!ok) {
        CloseHandle(out_r); CloseHandle(err_r);
        if (writer) { WaitForSingleObject(writer, INFINITE); CloseHandle(writer); }
        return -1;
    }
    while (out_r || err_r) {
        int a = gs_os_drain_pipe(&out_r, out);
        int b = gs_os_drain_pipe(&err_r, err);
        if (!a && !b && (out_r || err_r)) Sleep(1);
    }
    if (writer) { WaitForSingleObject(writer, INFINITE); CloseHandle(writer); }
    WaitForSingleObject(pi.hProcess, INFINITE);
    DWORD code = 0;
    GetExitCodeProcess(pi.hProcess, &code);
    CloseHandle(pi.hProcess);
    CloseHandle(pi.hThread);
    return (int64_t)code;
}
/* `run`'s program, sharing this process's standard streams. */
GS_API int64_t gs_os_run_inherit(sl_u8 argv, int64_t argc) {
    char **args = gs_os_run_args(argv, argc);
    if (!args) return -1;
    size_t len = 0, cap = 0;
    char *cmd = NULL;
    for (int64_t i = 0; i < argc; i++) gs_os_quote_arg(args[i], &cmd, &len, &cap);
    free(args);
    int wn = MultiByteToWideChar(CP_UTF8, 0, cmd, -1, NULL, 0);
    wchar_t *wcmd = wn > 0 ? (wchar_t *)malloc((size_t)wn * sizeof(wchar_t)) : NULL;
    if (!wcmd || !MultiByteToWideChar(CP_UTF8, 0, cmd, -1, wcmd, wn)) {
        free(cmd);
        free(wcmd);
        return -1;
    }
    free(cmd);
    STARTUPINFOW si;
    PROCESS_INFORMATION pi;
    memset(&si, 0, sizeof si);
    memset(&pi, 0, sizeof pi);
    si.cb = (DWORD)sizeof si;
    fflush(stdout);
    fflush(stderr);
    BOOL ok = CreateProcessW(NULL, wcmd, NULL, NULL, TRUE, 0, NULL, NULL, &si, &pi);
    free(wcmd);
    if (!ok) return -1;
    WaitForSingleObject(pi.hProcess, INFINITE);
    DWORD code = 0;
    GetExitCodeProcess(pi.hProcess, &code);
    CloseHandle(pi.hProcess);
    CloseHandle(pi.hThread);
    return (int64_t)code;
}
/* Starts argv[0] with standard streams on NUL; its process handle, or -1. */
GS_API int64_t gs_os_proc_start(sl_u8 argv, int64_t argc) {
    char **args = gs_os_run_args(argv, argc);
    if (!args) return -1;
    size_t len = 0, cap = 0;
    char *cmd = NULL;
    for (int64_t i = 0; i < argc; i++) gs_os_quote_arg(args[i], &cmd, &len, &cap);
    free(args);
    int wn = MultiByteToWideChar(CP_UTF8, 0, cmd, -1, NULL, 0);
    wchar_t *wcmd = wn > 0 ? (wchar_t *)malloc((size_t)wn * sizeof(wchar_t)) : NULL;
    if (!wcmd || !MultiByteToWideChar(CP_UTF8, 0, cmd, -1, wcmd, wn)) {
        free(cmd);
        free(wcmd);
        return -1;
    }
    free(cmd);
    SECURITY_ATTRIBUTES sa = { (DWORD)sizeof(SECURITY_ATTRIBUTES), NULL, TRUE };
    HANDLE nul_r = CreateFileW(L"NUL", GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE,
                               &sa, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    HANDLE nul_w = CreateFileW(L"NUL", GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                               &sa, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (nul_r == INVALID_HANDLE_VALUE || nul_w == INVALID_HANDLE_VALUE) {
        if (nul_r != INVALID_HANDLE_VALUE) CloseHandle(nul_r);
        if (nul_w != INVALID_HANDLE_VALUE) CloseHandle(nul_w);
        free(wcmd);
        return -1;
    }
    STARTUPINFOW si;
    PROCESS_INFORMATION pi;
    memset(&si, 0, sizeof si);
    memset(&pi, 0, sizeof pi);
    si.cb = (DWORD)sizeof si;
    si.dwFlags = STARTF_USESTDHANDLES;
    si.hStdInput = nul_r;
    si.hStdOutput = nul_w;
    si.hStdError = nul_w;
    BOOL ok = CreateProcessW(NULL, wcmd, NULL, NULL, TRUE, 0, NULL, NULL, &si, &pi);
    free(wcmd);
    CloseHandle(nul_r);
    CloseHandle(nul_w);
    if (!ok) return -1;
    CloseHandle(pi.hThread);
    return (int64_t)(intptr_t)pi.hProcess;
}

GS_API int64_t gs_os_proc_wait(int64_t pid) {
    if (pid < 0) return -1;
    HANDLE h = (HANDLE)(intptr_t)pid;
    WaitForSingleObject(h, INFINITE);
    DWORD code = 1;
    GetExitCodeProcess(h, &code);
    CloseHandle(h);
    return (int64_t)code;
}

/* (No wait for any process here: the caller waits for each in turn.) */
GS_API int64_t gs_os_proc_wait_any(void);
GS_API int64_t gs_os_proc_wait_any(void) { return -2; }

/* The Honk native acceptance driver currently requires POSIX processes. */
GS_API int64_t gs_os_run_bounded(sl_u8 argv, int64_t argc, sl_u8 cwd,
                                int64_t seconds, gs_rref out, gs_rref err) {
    (void)argv; (void)argc; (void)cwd; (void)seconds; (void)out; (void)err;
    return -1;
}
GS_API int64_t gs_os_worker_fork(void) { return -1; }
GS_API void gs_os_worker_exit(int64_t status) { (void)status; }
GS_API int64_t gs_os_worker_wait(int64_t pid) { (void)pid; return -1; }
#endif
"#####;
