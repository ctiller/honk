/* The host of fstest.honk: calls honk_init, then each export and trap fn,
   and prints a line per check; exits 0 when every one held. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <signal.h>
#include <unistd.h>
#include "fstest.h"

uint64_t on_event(uint64_t code);
uint64_t on_fatal(uint64_t code);
extern char gs_fs_failure[256];

static int bad;
static void expect(const char *what, int64_t got, int64_t want) {
    printf("%-34s %lld%s\n", what, (long long)got, got == want ? "" : "  FAILED");
    if (got != want) bad = 1;
}

uint64_t host_raise(uint64_t code) { return on_event(code); }
int64_t host_call_inner(int64_t n) { return inner(n); }
uint64_t held_tinner(uint64_t n);
uint64_t held_touter(uint64_t n);
int64_t host_cb(int64_t n) { return held_inner(n); }
uint64_t host_irq(uint64_t n) { return held_tinner(n); }

/* The runtime stops the processor with cli; hlt, which a process may not
   run: the fault is the stop. */
static void on_segv(int sig) {
    (void)sig;
    printf("%-34s %s\n", "unhandled failure in a trap stops", gs_fs_failure);
    _exit(bad || strstr(gs_fs_failure, "index 5 out of bounds") == NULL);
}

int main(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    honk_init(0, NULL);
    expect("index check caught", caught(0), -1);
    expect("overflow check caught", caught(1), -4);
    expect("native stack check caught", caught(2), -7);
    expect("data stack exhaustion caught", caught(3), -3);
    expect("exhaustion by resize caught", caught(4), -3);
    expect("exhaustion by interpolation caught", caught(5), -3);
    expect("integer and bool text", caught(6), 9);
    expect("no failure", caught(9), 4);
    expect("abort caught", aborted(1), 7);
    expect("no abort", aborted(0), 0);
    uint64_t buf[4] = {1, 2, 3, 4};
    expect("PhysMem sum", (int64_t)sum_phys((uint64_t)(uintptr_t)buf, 4), 10);
    expect("PhysMem wrote", (int64_t)buf[3], 8);
    expect("trap catches its own failure", (int64_t)on_event(0), -1);
    expect("trap fn from an extern, caught", nested(2), -7);
    expect("trap fn from an extern, clean", nested(9), 4);
    expect("export usable after the traps", caught(0), -1);
    expect("nested export handles its own", outer(0), 0);
    expect("export usable after nesting", caught(9), 4);
    expect("export's data kept across a nested export", held_outer(1), 123);
    expect("trap's data kept across a nested trap", (int64_t)held_touter(1), 123);
    expect("capacity caught, then pushes again", cap_again(1000000, 3), -6);
    signal(SIGSEGV, on_segv);
    on_fatal(5);
    printf("unhandled failure returned  FAILED\n");
    return 1;
}
