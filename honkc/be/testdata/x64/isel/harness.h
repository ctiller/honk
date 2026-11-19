/* The fixed part of the C harnesses honkc/be/x64/isel_harness.honk
   generates: bit conversions, and a signal handler that turns a ud2 at a
   trap-table address (or any other fault) into a longjmp carrying the IR
   trap code (or 1000 + the signal number). Each run is a child process
   (start_run), so that runs see fresh data objects. */
#define _GNU_SOURCE
#include <setjmp.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <ucontext.h>
#include <unistd.h>

typedef uint64_t u64;
static float F(uint32_t b) { float f; memcpy(&f, &b, 4); return f; }
static double D(u64 b) { double d; memcpy(&d, &b, 8); return d; }
static u64 BF(float f) { uint32_t b; memcpy(&b, &f, 4); return b; }
static u64 BD(double d) { u64 b; memcpy(&b, &d, 8); return b; }

struct trap { const char *fn; long at; int code; };
extern const struct trap isel_trap_table[];
static sigjmp_buf env;

static void on_signal(int sig, siginfo_t *si, void *ctx) {
    char *pc = (char *)((ucontext_t *)ctx)->uc_mcontext.gregs[REG_RIP];
    int code = 1000 + sig;
    (void)si;
    if (sig == SIGILL)
        for (int k = 0; isel_trap_table[k].fn; k++)
            if (isel_trap_table[k].fn + isel_trap_table[k].at == pc)
                code = isel_trap_table[k].code;
    siglongjmp(env, code);
}

static void setup(void) {
    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_sigaction = on_signal;
    sa.sa_flags = SA_SIGINFO | SA_NODEFER;
    sigaction(SIGILL, &sa, 0);
    sigaction(SIGFPE, &sa, 0);
    sigaction(SIGSEGV, &sa, 0);
    sigaction(SIGBUS, &sa, 0);
}

/* Forks: 1 in the child, which runs the case; the parent waits for it. */
static int start_run(void) {
    fflush(stdout);
    pid_t p = fork();
    if (p == 0)
        return 1;
    int status;
    waitpid(p, &status, 0);
    return 0;
}
