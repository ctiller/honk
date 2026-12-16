/* Runs trapret.honk: a timer signal enters tick while spin (argument
   "trap") or espin ("export") loops, and tick's return must stop the
   processor (a fault in a process). */
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/time.h>
#include <unistd.h>
#include "trapret.h"

extern char gs_fs_failure[256];
static volatile uint8_t flag;
static int export_mode;

static void on_alarm(int sig) {
    (void)sig;
    tick((uint64_t)(uintptr_t)&flag);
}

static void on_segv(int sig) {
    (void)sig;
    int ok = strstr(gs_fs_failure, "returned to Honk code") != NULL;
    printf("%-34s %s%s\n", export_mode ? "a trap returning into an export stops" : "a trap returning into a trap stops", gs_fs_failure, ok ? "" : "  FAILED");
    fflush(stdout);
    _exit(!ok);
}

int main(int argc, char **argv) {
    export_mode = argc > 1 && strcmp(argv[1], "export") == 0;
    honk_init(0, NULL);
    signal(SIGSEGV, on_segv);
    signal(SIGALRM, on_alarm);
    struct itimerval t = {{0, 0}, {0, 20000}};
    setitimer(ITIMER_REAL, &t, NULL);
    if (export_mode)
        espin((uint64_t)(uintptr_t)&flag);
    else
        spin((uint64_t)(uintptr_t)&flag);
    printf("%-34s %s\n", export_mode ? "a trap returning into an export stops" : "a trap returning into a trap stops", "returned  FAILED");
    return 1;
}
