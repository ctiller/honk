pub const RUNTIME_OS_PROCESS: &str = r#####"
/* Process::run's default handler (stdlib/prelude.honk, effects §3.5): runs
   argv[0] with argv, argc arguments each followed by a 0 byte in argv,
   feeding it input and appending what it writes to out and err. Its exit
   status, 128 + the signal that ended it, or -1 if it did not start. */

#ifndef _WIN32
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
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

GS_API int64_t gs_os_run(sl_u8 argv, int64_t argc, sl_u8 input, gs_rref out, gs_rref err) {
    char **args = gs_os_run_args(argv, argc);
    if (!args) return -1;
    int in_p[2] = { -1, -1 }, out_p[2] = { -1, -1 }, err_p[2] = { -1, -1 };
    int st_p[2] = { -1, -1 };
    if (!gs_os_cloexec_pipe(in_p) || !gs_os_cloexec_pipe(out_p) ||
        !gs_os_cloexec_pipe(err_p) || !gs_os_cloexec_pipe(st_p)) {
        gs_os_close_pipe(in_p);
        gs_os_close_pipe(out_p);
        gs_os_close_pipe(err_p);
        gs_os_close_pipe(st_p);
        free(args);
        return -1;
    }
    fflush(stdout);
    fflush(stderr);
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
    close(in_p[0]);
    close(out_p[1]);
    close(err_p[1]);
    close(st_p[1]);
    in_p[0] = out_p[1] = err_p[1] = st_p[1] = -1;
    free(args);
    int started = pid > 0;
    if (started) {
        int e;
        ssize_t n;
        do n = read(st_p[0], &e, sizeof e);
        while (n < 0 && errno == EINTR);
        started = n == 0;
    }
    close(st_p[0]);
    if (!started) {
        gs_os_close_pipe(in_p);
        gs_os_close_pipe(out_p);
        gs_os_close_pipe(err_p);
        if (pid > 0) waitpid(pid, NULL, 0);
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

typedef struct {
    HANDLE h;
    sl_u8 data;   /* to write, or */
    gs_rref out;  /* to read into */
    int writing;
} gs_os_pipe_job;

static DWORD WINAPI gs_os_pipe_worker(LPVOID arg) {
    gs_os_pipe_job *j = (gs_os_pipe_job *)arg;
    if (j->writing) {
        int64_t fed = 0;
        while (fed < j->data.len) {
            DWORD n = 0, want = (DWORD)(j->data.len - fed > 65536 ? 65536 : j->data.len - fed);
            if (!WriteFile(j->h, j->data.data + fed, want, &n, NULL)) break;
            fed += n;
        }
    } else {
        uint8_t buf[65536];
        DWORD n = 0;
        while (ReadFile(j->h, buf, (DWORD)sizeof buf, &n, NULL) && n > 0)
            gs_bld_append(j->out, buf, (int64_t)n);
    }
    CloseHandle(j->h);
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
    fflush(stdout);
    fflush(stderr);
    BOOL ok = CreateProcessW(NULL, wcmd, NULL, NULL, TRUE, 0, NULL, NULL, &si, &pi);
    free(wcmd);
    CloseHandle(in_r);
    CloseHandle(out_w);
    CloseHandle(err_w);
    if (!ok) {
        CloseHandle(in_w); CloseHandle(out_r); CloseHandle(err_r);
        return -1;
    }
    gs_os_pipe_job feed = { in_w, input, out, 1 };
    gs_os_pipe_job errs = { err_r, input, err, 0 };
    gs_os_pipe_job outs = { out_r, input, out, 0 };
    HANDLE t1 = CreateThread(NULL, 0, gs_os_pipe_worker, &feed, 0, NULL);
    HANDLE t2 = CreateThread(NULL, 0, gs_os_pipe_worker, &errs, 0, NULL);
    if (!t1) gs_os_pipe_worker(&feed);
    if (!t2) gs_os_pipe_worker(&errs);
    gs_os_pipe_worker(&outs);
    if (t1) { WaitForSingleObject(t1, INFINITE); CloseHandle(t1); }
    if (t2) { WaitForSingleObject(t2, INFINITE); CloseHandle(t2); }
    WaitForSingleObject(pi.hProcess, INFINITE);
    DWORD code = 0;
    GetExitCodeProcess(pi.hProcess, &code);
    CloseHandle(pi.hProcess);
    CloseHandle(pi.hThread);
    return (int64_t)code;
}
#endif
"#####;
