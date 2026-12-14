/* Runs reenter.honk: its text must come back as written; with argument
   "deep", the host's endless calls back into rec must stop the processor
   (a fault in a process) with Check::stack's message. */
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include "reenter.h"

extern char gs_fs_failure[256];

int64_t host_cb(int64_t n) { return push_many(n); }
int64_t host_rec(int64_t n) { return rec(n); }

static char got[64];
void show(const uint8_t *p, int64_t n) {
    if (n > 0 && (size_t)n < sizeof got) memcpy(got, p, (size_t)n);
}

static void on_segv(int sig) {
    (void)sig;
    int ok = strstr(gs_fs_failure, "native call stack overflow") != NULL;
    printf("%-34s %s%s\n", "host re-entry without end stops", gs_fs_failure, ok ? "" : "  FAILED");
    fflush(stdout);
    _exit(!ok);
}

int main(int argc, char **argv) {
    honk_init(0, NULL);
    if (argc > 1 && strcmp(argv[1], "deep") == 0) {
        signal(SIGSEGV, on_segv);
        rec(1000000);
        printf("%-34s %s\n", "host re-entry without end stops", "returned  FAILED");
        return 1;
    }
    held_text(5);
    int ok = strcmp(got, "hello 5 world") == 0;
    printf("%-34s %s%s\n", "text kept across a nested export", got, ok ? "" : "  FAILED");
    return ok ? 0 : 1;
}
