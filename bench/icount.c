// icount <out-hist> <exe> [args]: runs exe under ptrace single-step, counting
// every executed user instruction (the dynamic loader and libraries
// included); writes "rip count" lines for every address to out-hist and the
// total to stderr. bench/icount_kinds.py splits a histogram by kind.
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <sys/ptrace.h>
#include <sys/wait.h>
#include <sys/user.h>
#include <string.h>
#define HB (1u << 22)
static unsigned long keys[HB]; static unsigned long vals[HB];
static void add(unsigned long k) {
    unsigned long h = (k * 0x9E3779B97F4A7C15ul) >> 42;
    while (keys[h] && keys[h] != k) h = (h + 1) & (HB - 1);
    keys[h] = k; vals[h]++;
}
int main(int argc, char **argv) {
    pid_t p = fork();
    if (p == 0) { ptrace(PTRACE_TRACEME, 0, 0, 0); execv(argv[2], argv + 2); _exit(127); }
    int st; waitpid(p, &st, 0);
    unsigned long n = 0;
    while (1) {
        struct user_regs_struct r;
        ptrace(PTRACE_GETREGS, p, 0, &r);
        add(r.rip + 1); n++;
        if (ptrace(PTRACE_SINGLESTEP, p, 0, 0) < 0) break;
        waitpid(p, &st, 0);
        if (WIFEXITED(st) || WIFSIGNALED(st)) break;
    }
    FILE *f = fopen(argv[1], "w");
    for (unsigned i = 0; i < HB; i++) if (keys[i]) fprintf(f, "%lx %lu\n", keys[i] - 1, vals[i]);
    fclose(f);
    fprintf(stderr, "instructions %lu\n", n);
    return 0;
}
