/* Runs reenter.honk: its text must come back as written. With argument
   "deep", the host's endless calls back into rec must stop the processor
   (a fault in a process) with Check::stack's message; with "exit", its
   honk_exit inside an extern call must stop it too. */
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include "reenter.h"

extern char gs_fs_failure[256];
static const char *mode = "", *label, *want;

int64_t host_cb(int64_t n) {
    if (strcmp(mode, "exit") == 0) honk_exit();
    return push_many(n);
}
int64_t host_rec(int64_t n) { return rec(n); }

static char got[64];
void show(const uint8_t *p, int64_t n) {
    if (n > 0 && (size_t)n < sizeof got) memcpy(got, p, (size_t)n);
}

static void on_segv(int sig) {
    (void)sig;
    int ok = strstr(gs_fs_failure, want) != NULL;
    printf("%-34s %s%s\n", label, gs_fs_failure, ok ? "" : "  FAILED");
    fflush(stdout);
    _exit(!ok);
}

int main(int argc, char **argv) {
    honk_init(0, NULL);
    if (argc > 1) {
        mode = argv[1];
        int deep = strcmp(mode, "deep") == 0;
        label = deep ? "host re-entry without end stops" : "honk_exit in an extern stops";
        want = deep ? "native call stack overflow" : "before every entry had returned";
        signal(SIGSEGV, on_segv);
        if (deep) rec(1000000);
        else held_text(5);
        printf("%-34s %s\n", label, "returned  FAILED");
        return 1;
    }
    held_text(5);
    int ok = strcmp(got, "hello 5 world") == 0;
    printf("%-34s %s%s\n", "text kept across a nested export", got, ok ? "" : "  FAILED");
    honk_exit();
    honk_init(0, NULL);
    held_text(5);
    int again = strcmp(got, "hello 5 world") == 0;
    printf("%-34s %s%s\n", "and after honk_exit and honk_init", got, again ? "" : "  FAILED");
    return ok && again ? 0 : 1;
}
